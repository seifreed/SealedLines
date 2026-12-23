//! Casos de uso sobre dobles en memoria: fallos entre pasos que el almacén y
//! el disco reales no dejan provocar, y caducidades con un reloj falso.
use crate::{
    AppError, ExportResult, Mode, OperationId, Output, ReservedOutput,
    initial::{commit_initial, preview_chosen, preview_initial},
    ports::{CaseStore as _, Clock as _, Exchange, WriteStep},
    retry::retry_export,
    test_support::{FakeClock, MemoryFiles, MemoryStore},
};
use sealedlines_protocol::{
    Error, FrozenLine, SourceCase, SourcePreview,
    test_support::{FormatVersion as _, ReceiptLayout as _, issue_v2_at},
};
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
    let listed = bench.store.list_cases(0).unwrap();
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].id, id);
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
/// selecciona una posición de relleno, empiece donde empiece el tramo.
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
    // Tres mensajes en un recibo de dieciséis posiciones: el tramo al
    // principio, en medio y al final.
    for offset in [0, 6, 13] {
        let source = issue_v2_at(draft(), "Destino".into(), offset).unwrap();
        assert_eq!(source.first_position(), offset + 1);
        for chosen in [&[0][..], &[4], &[16], &[3, 4], &[u16::MAX], &[]] {
            let refused = preview_chosen(&source, &bench.clock, chosen);
            assert!(matches!(refused, Err(Error::Draft)), "{offset}: {chosen:?}");
        }
        let accepted = preview_chosen(&source, &bench.clock, &[1, 3]).unwrap();
        assert_eq!(accepted.cumulative(), [offset + 1, offset + 3]);
    }
    // Lo que el caso de uso completo rechaza es lo mismo.
    let refused = preview_initial(&bench.clock, draft(), "Destino".into(), &[4]);
    assert!(matches!(refused, Err(Error::Draft)));
}

/// Decisión 0006: cada destinatario lleva una etiqueta distinta. Lo decide
/// el caso de uso antes de firmar, con un rechazo propio.
#[test]
fn initial_label_of_another_case_is_refused_before_signing_anything() {
    let mut bench = Bench::new();
    let first = Path::new("/intercambio/primera.slines");
    let ExportResult::Written { receipt_id, .. } = bench.commit(first) else {
        panic!("La primera entrega debe escribirse");
    };
    let second = Path::new("/intercambio/segunda.slines");
    let (source, preview) = bench.reviewed();
    let refused = commit_initial(
        &mut bench.ports(),
        source,
        preview,
        Some(Output::File(second)),
        false,
    );
    assert_eq!(refused, Err(AppError::LabelTaken));
    // Ni archivo ni expediente nuevo: sigue habiendo solo el primero.
    assert_eq!(bench.files.contents(second), None);
    let listed = bench.store.list_cases(0).unwrap();
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].id, receipt_id);
    assert_eq!(listed[0].label.as_deref(), Some("Destino ficticio"));
    // Cancelar no llega a comprobar nada.
    let (source, preview) = bench.reviewed();
    let cancelled = commit_initial(&mut bench.ports(), source, preview, None, false);
    assert_eq!(cancelled, Ok(ExportResult::Cancelled));
}

/// El almacén en memoria cumple la misma restricción que el real: guardar
/// dos expedientes con la misma etiqueta falla.
#[test]
fn port_memory_store_refuses_a_repeated_label_like_the_real_one() {
    let mut bench = Bench::new();
    let issued = |bench: &Bench| {
        let (mut source, preview) = bench.reviewed();
        source.approve(preview, false, bench.clock.now()).unwrap();
        source
    };
    let (first, second) = (issued(&bench), issued(&bench));
    bench.store.save_source(&first, None).unwrap();
    assert!(bench.store.label_in_use("Destino ficticio").unwrap());
    assert!(!bench.store.label_in_use("Otro destino").unwrap());
    // Guardar otra vez el mismo expediente no es repetir la etiqueta.
    bench.store.save_source(&first, None).unwrap();
    assert_eq!(
        bench.store.save_source(&second, None),
        Err(crate::VaultError::Write)
    );
}
