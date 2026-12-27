//! Escritura de la entrega inicial sobre dobles en memoria: fallos entre pasos que el
//! almacén y el disco reales no dejan provocar, y caducidades con un reloj falso.
use super::bench::{Bench, initial_output, pending_id, written};
use crate::{
    AppError, OperationId, Output,
    ports::{CaseIndex as _, WriteStep},
};
use sealedlines_diagnostics::testing::{capture, named};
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

/// Escrito el archivo sin poder anotarlo, consta una vez con ese paso y el
/// error del almacén, y no como archivo escrito.
#[test]
fn log_file_written_but_not_marked_is_one_warning_at_that_step() {
    let mut bench = Bench::new();
    bench.store.refuse_mark(true);
    let (result, events) = capture(|| bench.commit(Path::new(FIRST)));
    pending_id(result);
    let pending = named(&events, "delivery.pending");
    assert_eq!(pending.len(), 1);
    assert_eq!(pending[0]["level"], "WARN");
    assert_eq!(pending[0]["step"], "mark_written");
    assert_eq!(pending[0]["error_code"], crate::VaultError::Write.code());
    assert!(named(&events, "delivery.written").is_empty());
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
        .fail_next_write(WriteStep::Confirm, std::io::ErrorKind::StorageFull);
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

/// El archivo puede quedar con su nombre y fallar después, al confirmarlo:
/// la salida sigue pendiente, porque lo escrito no consta como seguro, y el
/// nombre ya está ocupado. Repetirla ahí no sustituye lo que hay; en otra
/// ruta se escribe y queda anotada.
#[test]
fn port_output_published_but_unconfirmed_stays_pending_and_keeps_its_name() {
    let mut bench = Bench::new();
    let path = Path::new(FIRST);
    bench
        .files
        .publish_unconfirmed_next(std::io::ErrorKind::StorageFull);
    let (result, events) = capture(|| bench.commit(path));
    let id = pending_id(result);
    let pending = named(&events, "delivery.pending");
    assert_eq!(pending.len(), 1);
    assert_eq!(pending[0]["step"], "confirm");
    let reserved = bench.store.reserved(&id, &OperationId::initial()).unwrap();
    assert_eq!(bench.files.contents(path), Some(reserved.clone()));
    assert_eq!(bench.store.outputs(&id).unwrap(), [initial_output(false)]);
    let (again, events) = capture(|| bench.retry(&id, path));
    assert_eq!(pending_id(again), id);
    assert_eq!(named(&events, "file.overwrite_refused").len(), 1);
    assert_eq!(bench.store.outputs(&id).unwrap(), [initial_output(false)]);
    let other = Path::new("/intercambio/copia.slines");
    assert_eq!(bench.retry(&id, other), written(&id));
    assert_eq!(bench.files.contents(other), Some(reserved));
    assert_eq!(bench.store.outputs(&id).unwrap(), [initial_output(true)]);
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
        bench.issue(source, preview, Output::File(path), false),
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
    let id = source.receipt_id().to_owned();
    bench.clock.advance(Duration::from_secs(119));
    let result = bench
        .issue(source, preview, Output::File(path), false)
        .unwrap();
    assert_eq!(result, written(&id));
}

/// Elegir un archivo que ya existe se dice antes de firmar o reservar nada,
/// con un único aviso; uno libre no deja rastro.
#[test]
fn destination_that_already_exists_is_refused_with_one_warning() {
    let mut bench = Bench::new();
    let first = Path::new(FIRST);
    bench.commit(first);
    let (taken, events) = capture(|| crate::destination_taken(&bench.files, first));
    assert!(taken);
    let refused = named(&events, "file.overwrite_refused");
    assert_eq!(refused.len(), 1);
    assert_eq!(refused[0]["level"], "WARN");
    assert_eq!(refused[0]["step"], "choose");
    let free = Path::new("/intercambio/libre.slines");
    let (taken, events) = capture(|| crate::destination_taken(&bench.files, free));
    assert!(!taken);
    assert!(events.is_empty());
}

/// Una entrega que no cabe en un envío por códigos no se firma ni se
/// reserva: se dice antes de comprometer nada.
#[test]
fn delivery_too_large_for_codes_is_refused_before_committing_anything() {
    let mut bench = Bench::new();
    let (source, preview) = bench.reviewed_beyond_codes();
    let (result, events) = capture(|| bench.issue(source, preview, Output::Codes, true));
    assert_eq!(
        result,
        Err(AppError::Codes(
            sealedlines_protocol::codes::CodeError::TooLarge
        ))
    );
    let rejected = named(&events, "codes.rejected");
    assert_eq!(rejected.len(), 1);
    assert_eq!(rejected[0]["reason"], "size");
    assert_eq!(rejected[0]["error_code"], "QR_TOO_LARGE");
    assert!(bench.store.list_cases(0).unwrap().is_empty());
}

/// Una escritura que falla deja un único aviso con el paso y la clase del
/// fallo. Solo el destino que ya existe al publicar es un archivo que no se
/// sustituye; lo demás es una salida que queda pendiente.
#[test]
fn failed_write_is_one_warning_with_its_step_and_kind() {
    use std::io::ErrorKind::{AlreadyExists, PermissionDenied, StorageFull};
    for (step, kind, event) in [
        (WriteStep::Publish, AlreadyExists, "file.overwrite_refused"),
        (WriteStep::Publish, PermissionDenied, "delivery.pending"),
        (WriteStep::Confirm, AlreadyExists, "delivery.pending"),
        (WriteStep::Confirm, StorageFull, "delivery.pending"),
    ] {
        let mut bench = Bench::new();
        bench.files.fail_next_write(step, kind);
        let (result, events) = capture(|| bench.commit(Path::new(FIRST)));
        pending_id(result);
        let warnings: Vec<_> = events.iter().filter(|e| e["level"] == "WARN").collect();
        assert_eq!(warnings.len(), 1, "{step:?} {kind:?}");
        assert_eq!(warnings[0]["event_name"], event, "{step:?} {kind:?}");
        assert_eq!(warnings[0]["step"], step.name());
        assert_eq!(warnings[0]["error_type"], format!("{kind:?}"));
        assert!(named(&events, "delivery.written").is_empty());
    }
}

/// La salida escrita consta una vez, con su tamaño.
#[test]
fn written_delivery_is_one_event_with_its_size() {
    let mut bench = Bench::new();
    let path = Path::new(FIRST);
    let (_, events) = capture(|| bench.commit(path));
    let written = named(&events, "delivery.written");
    assert_eq!(written.len(), 1);
    assert_eq!(written[0]["level"], "INFO");
    assert_eq!(
        written[0]["bytes"],
        bench.files.contents(path).unwrap().len()
    );
}
