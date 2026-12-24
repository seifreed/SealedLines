//! Escritura de la entrega inicial sobre dobles en memoria: fallos entre pasos que el
//! almacén y el disco reales no dejan provocar, y caducidades con un reloj falso.
use super::bench::{Bench, initial_output, pending_id, written};
use crate::initial::preview_initial;
use crate::{
    AppError, ExportResult, OperationId, Output,
    ports::{CaseIndex as _, WriteStep},
};
use sealedlines_diagnostics::testing::{capture, named};
use sealedlines_protocol::{Error, FrozenLine};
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
        bench.issue(source, preview, Some(Output::File(path)), false),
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
    let result = bench
        .issue(source, preview, Some(Output::File(path)), false)
        .unwrap();
    assert!(matches!(result, ExportResult::Written { .. }));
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
    let draft: Vec<FrozenLine> = (0..40)
        .map(|_| FrozenLine {
            alias: "A".into(),
            text: "x".repeat(sealedlines_protocol::TEXT_LIMIT),
        })
        .collect();
    let chosen: Vec<u16> = (1..=40).collect();
    let label = "Destino ficticio".into();
    let (source, preview) = preview_initial(&mut bench.ports(), draft, label, &chosen).unwrap();
    let (result, events) = capture(|| bench.issue(source, preview, Some(Output::Codes), true));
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

/// Un error de la aplicación se escribe con nombres fijos y nombra su causa
/// cuando viene de otra capa.
#[test]
fn application_error_is_written_as_a_fixed_name_and_keeps_its_source() {
    use std::error::Error as _;
    let wrapped = AppError::Protocol(Error::StalePreview);
    assert_eq!(wrapped.to_string(), "PROTO_STALE_PREVIEW");
    assert_eq!(
        wrapped.source().map(ToString::to_string).as_deref(),
        Some("PROTO_STALE_PREVIEW")
    );
    assert_eq!(
        AppError::Vault(crate::VaultError::Locked).to_string(),
        "VAULT_LOCKED"
    );
    for (own, name) in [
        (AppError::Input, "APP_INPUT"),
        (
            AppError::Unconfirmed(crate::Confirmation::Wipe),
            "UI_CONFIRMATION",
        ),
        (AppError::ExchangeKind(crate::Mode::Viewer), "exchange_kind"),
        (AppError::LabelTaken, "label_taken"),
        (AppError::NoImport, "no_import"),
        (AppError::NoReview, "no_review"),
        (AppError::NoDraft, "no_draft"),
        (AppError::PageOutOfRange, "page_out_of_range"),
        (AppError::ModeRequired, "mode_required"),
        (AppError::Directory, "directory"),
        (AppError::Unwatched, "unwatched"),
    ] {
        assert_eq!(own.to_string(), name);
        assert!(own.source().is_none());
    }
}
