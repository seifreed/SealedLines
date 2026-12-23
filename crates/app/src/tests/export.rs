//! Escritura de la entrega inicial sobre dobles en memoria: fallos entre pasos que el
//! almacén y el disco reales no dejan provocar, y caducidades con un reloj falso.
use super::bench::{Bench, initial_output, pending_id, written};
use crate::{
    AppError, ExportResult, OperationId, Output,
    initial::commit_initial,
    ports::{CaseStore as _, WriteStep},
};
use sealedlines_protocol::Error;
use std::{path::Path, time::Duration};

const FIRST: &str = "/intercambio/inicial.slines";

/// Entrega cuyo archivo se escribió sin que el almacén llegara a anotarlo. Devuelve su
/// identificador y los bytes reservados, con el almacén ya dispuesto a anotar.
fn written_but_unmarked(bench: &mut Bench) -> (String, Vec<u8>) {
    bench.store.refuse_mark(true);
    let id = pending_id(bench.commit(Path::new(FIRST)));
    let reserved = bench.store.reserved(&id, &OperationId::initial()).unwrap();
    bench.store.refuse_mark(false);
    (id, reserved)
}

/// El archivo existe con los bytes reservados, pero no consta como escrito.
#[test]
fn port_file_written_but_not_marked_stays_pending() {
    let mut bench = Bench::new();
    let first = Path::new(FIRST);
    bench.store.refuse_mark(true);
    let id = pending_id(bench.commit(first));
    // El archivo existe con los bytes reservados, pero no consta como escrito.
    let reserved = bench.store.reserved(&id, &OperationId::initial()).unwrap();
    assert_eq!(bench.files.contents(first), Some(reserved.clone()));
    assert_eq!(bench.store.outputs(&id).unwrap(), [initial_output(false)]);
}

/// Repetir sobre el mismo archivo no lo sustituye: sigue pendiente.
#[test]
fn port_retry_over_the_written_file_does_not_replace_it() {
    let mut bench = Bench::new();
    let first = Path::new(FIRST);
    let (id, reserved) = written_but_unmarked(&mut bench);
    assert_eq!(pending_id(bench.retry(&id, first)), id);
    assert_eq!(bench.files.contents(first), Some(reserved.clone()));
}

/// En otra ruta se escribe lo mismo, sin volver a firmar, y queda anotado.
#[test]
fn port_retry_on_another_path_writes_the_same_bytes_and_marks_them() {
    let mut bench = Bench::new();
    let (id, reserved) = written_but_unmarked(&mut bench);
    let second = Path::new("/intercambio/copia.slines");
    assert_eq!(bench.retry(&id, second), written(&id));
    assert_eq!(bench.files.contents(second), Some(reserved));
    assert_eq!(bench.store.outputs(&id).unwrap(), [initial_output(true)]);
}

/// Entrega cuya escritura falló al sincronizar. Devuelve su identificador.
fn failed_write(bench: &mut Bench, path: &Path) -> String {
    bench
        .files
        .fail_next_write(WriteStep::Sync, std::io::ErrorKind::StorageFull);
    pending_id(bench.commit(path))
}

/// Nada llegó al disco, pero la entrega ya está comprometida y guardada.
#[test]
fn port_failed_write_keeps_the_case_and_its_reserved_output() {
    let mut bench = Bench::new();
    let path = Path::new(FIRST);
    let id = failed_write(&mut bench, path);
    assert_eq!(bench.files.contents(path), None);
    let listed = bench.store.list_cases(0).unwrap();
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].id, id);
    assert_eq!(bench.store.outputs(&id).unwrap(), [initial_output(false)]);
}

#[test]
fn port_retry_after_a_failed_write_writes_the_reserved_output() {
    let mut bench = Bench::new();
    let path = Path::new(FIRST);
    let id = failed_write(&mut bench, path);
    let reserved = bench.store.reserved(&id, &OperationId::initial()).unwrap();
    assert_eq!(bench.retry(&id, path), written(&id));
    assert_eq!(bench.files.contents(path), Some(reserved));
    assert_eq!(bench.store.outputs(&id).unwrap(), [initial_output(true)]);
}

#[test]
fn port_preview_expired_by_the_clock_signs_and_saves_nothing() {
    let mut bench = Bench::new();
    let path = Path::new(FIRST);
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
}

/// Un segundo antes de caducar, la misma revisión se emite.
#[test]
fn port_preview_one_second_before_expiring_is_emitted() {
    let mut bench = Bench::new();
    let path = Path::new(FIRST);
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
