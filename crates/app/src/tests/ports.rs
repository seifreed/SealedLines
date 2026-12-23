//! Casos de uso sobre dobles en memoria: fallos entre pasos que el almacén y
//! el disco reales no dejan provocar, y caducidades con un reloj falso.
use crate::{
    AppError, ExportResult, Mode, OperationId, Output, ReservedOutput,
    initial::{commit_initial, preview_initial},
    ports::{Cases as _, Exchange, Outbox as _, WriteStep},
    retry::retry_export,
    test_support::{FakeClock, MemoryFiles, MemoryStore},
};
use sealedlines_protocol::{Error, FrozenLine, SourceCase, SourcePreview};
use std::{path::Path, time::Duration};

/// Almacén de la fuente, archivos y reloj, todo en memoria.
struct Bench {
    store: MemoryStore,
    files: MemoryFiles,
    clock: FakeClock,
}
impl Bench {
    fn new() -> Self {
        Self {
            store: MemoryStore::new(Mode::Source),
            files: MemoryFiles::default(),
            clock: FakeClock::new(),
        }
    }
    fn ports(&mut self) -> Exchange<'_> {
        Exchange {
            store: &mut self.store,
            files: &self.files,
            clock: &self.clock,
        }
    }
    /// Borrador ficticio de tres mensajes con la vista de entregar el tercero.
    fn reviewed(&self) -> (SourceCase, SourcePreview) {
        let draft = (1..=3)
            .map(|n| FrozenLine {
                alias: "A".into(),
                text: format!("Mensaje ficticio {n}"),
            })
            .collect();
        preview_initial(&self.clock, draft, "Destino ficticio".into(), &[3]).unwrap()
    }
    /// Emite la entrega inicial hacia `path`.
    fn commit(&mut self, path: &Path) -> ExportResult {
        let (source, preview) = self.reviewed();
        commit_initial(
            &mut self.ports(),
            source,
            preview,
            Some(Output::File(path)),
            false,
        )
        .unwrap()
    }
    fn retry(&mut self, id: &str, path: &Path) -> ExportResult {
        retry_export(
            &mut self.ports(),
            id,
            &OperationId::initial(),
            Some(Output::File(path)),
        )
        .unwrap()
    }
}
fn pending_id(result: ExportResult) -> String {
    let ExportResult::Pending { receipt_id, .. } = result else {
        panic!("La salida debe quedar pendiente: {result:?}");
    };
    receipt_id
}
/// La salida inicial de un expediente, escrita o no.
fn initial_output(written: bool) -> ReservedOutput {
    ReservedOutput {
        operation_id: OperationId::initial(),
        written,
    }
}
fn written(id: &str) -> ExportResult {
    ExportResult::Written {
        receipt_id: id.into(),
        operation_id: OperationId::initial(),
    }
}

#[test]
fn port_file_written_but_not_marked_stays_pending_and_can_be_repeated() {
    let mut bench = Bench::new();
    let first = Path::new("/intercambio/inicial.slines");
    bench.store.refuse_mark(true);
    let id = pending_id(bench.commit(first));
    // El archivo existe con los bytes reservados, pero no consta como escrito.
    let reserved = bench.store.reserved(&id, &OperationId::initial()).unwrap();
    assert_eq!(bench.files.contents(first), Some(reserved.clone()));
    assert_eq!(bench.store.outputs(&id).unwrap(), [initial_output(false)]);
    // Repetir sobre el mismo archivo no lo sustituye: sigue pendiente.
    bench.store.refuse_mark(false);
    assert_eq!(pending_id(bench.retry(&id, first)), id);
    assert_eq!(bench.files.contents(first), Some(reserved.clone()));
    // En otra ruta se escribe lo mismo, sin volver a firmar, y queda anotado.
    let second = Path::new("/intercambio/copia.slines");
    assert_eq!(bench.retry(&id, second), written(&id));
    assert_eq!(bench.files.contents(second), Some(reserved));
    assert_eq!(bench.store.outputs(&id).unwrap(), [initial_output(true)]);
}

#[test]
fn port_failed_write_keeps_the_reserved_output_for_a_retry() {
    let mut bench = Bench::new();
    let path = Path::new("/intercambio/inicial.slines");
    bench
        .files
        .fail_next_write(WriteStep::Sync, std::io::ErrorKind::StorageFull);
    let id = pending_id(bench.commit(path));
    // Nada llegó al disco, pero la entrega ya está comprometida y guardada.
    assert_eq!(bench.files.contents(path), None);
    assert_eq!(
        bench.store.list_cases(0).unwrap(),
        std::slice::from_ref(&id)
    );
    assert_eq!(bench.store.outputs(&id).unwrap(), [initial_output(false)]);
    let reserved = bench.store.reserved(&id, &OperationId::initial()).unwrap();
    assert_eq!(bench.retry(&id, path), written(&id));
    assert_eq!(bench.files.contents(path), Some(reserved));
    assert_eq!(bench.store.outputs(&id).unwrap(), [initial_output(true)]);
}

#[test]
fn port_preview_expires_with_the_clock_and_nothing_is_signed_or_saved() {
    let mut bench = Bench::new();
    let path = Path::new("/intercambio/inicial.slines");
    let (source, preview) = bench.reviewed();
    bench.clock.advance(Duration::from_secs(120));
    assert_eq!(
        commit_initial(
            &mut bench.ports(),
            source,
            preview,
            Some(Output::File(path)),
            false
        ),
        Err(AppError::Protocol(Error::StalePreview))
    );
    assert!(bench.store.list_cases(0).unwrap().is_empty());
    assert_eq!(bench.files.contents(path), None);
    // Un segundo antes de caducar, la misma revisión se emite.
    let (source, preview) = bench.reviewed();
    bench.clock.advance(Duration::from_secs(119));
    let result = commit_initial(
        &mut bench.ports(),
        source,
        preview,
        Some(Output::File(path)),
        false,
    )
    .unwrap();
    assert!(matches!(result, ExportResult::Written { .. }));
}

/// Decisión 0025: el caso de uso emite todo expediente nuevo en v2 y traduce
/// el número de cada mensaje del borrador a su posición en el recibo.
#[test]
fn initial_new_cases_are_padded_and_the_choice_is_translated_to_receipt_positions() {
    let bench = Bench::new();
    let (source, preview) = bench.reviewed();
    assert_eq!(source.format_version(), 2);
    assert_eq!(source.receipt_positions(), 16);
    // Se eligió el tercer mensaje: su posición es la tercera del tramo, esté
    // donde esté el tramo dentro del recibo.
    let third = source.first_position() + 2;
    assert_eq!(preview.cumulative(), [third]);
    assert_eq!(source.position_of(3), third);
    assert_eq!(preview.output().len(), 16);
}

/// Un número que no es de ningún mensaje del borrador se rechaza: nunca
/// selecciona una posición de relleno.
#[test]
fn initial_choice_outside_the_draft_is_rejected() {
    let bench = Bench::new();
    let draft = || {
        (1..=3)
            .map(|n| FrozenLine {
                alias: "A".into(),
                text: format!("Mensaje ficticio {n}"),
            })
            .collect::<Vec<_>>()
    };
    // Se repite porque el desplazamiento del tramo es aleatorio.
    for _ in 0..8 {
        for chosen in [&[0][..], &[4], &[16], &[3, 4], &[u16::MAX], &[]] {
            let refused = preview_initial(&bench.clock, draft(), "Destino".into(), chosen);
            assert!(matches!(refused, Err(Error::Profile)), "{chosen:?}");
        }
    }
}
