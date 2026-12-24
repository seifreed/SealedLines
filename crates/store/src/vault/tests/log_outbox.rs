//! Registro de la salida reservada: lo que ya no es lo que el caso emitiría y lo que no llegó a
//! anotarse como escrito.
use super::*;
use crate::tests::compose::{commit_initial, make_request, retry_export};
use sealedlines_app::{AppError, ExportResult, OperationId, Output};

/// Almacén del lector con una petición de la posición 1 escrita en
/// `request.slines` y reservada en la salida.
struct WrittenRequest {
    temp: tempfile::TempDir,
    vault: ViewerVault,
    case: ViewerCase,
    id: String,
    operation_id: OperationId,
    first: std::path::PathBuf,
}

fn written_request() -> WrittenRequest {
    let temp = private_temp();
    let mut vault = ViewerVault::create(&temp.path().join("viewer.db"), phrase()).unwrap();
    let case = synthetic_viewer();
    let id = case.receipt_id().to_owned();
    vault.save_viewer(&case, None).unwrap();
    let first = temp.path().join("request.slines");
    let ExportResult::Written { operation_id, .. } =
        make_request(&mut vault, &id, 1, Some(Output::File(&first))).unwrap()
    else {
        panic!("La petición debe quedar escrita");
    };
    WrittenRequest {
        temp,
        vault,
        case,
        id,
        operation_id,
        first,
    }
}

/// Con `bytes` en lugar de la petición reservada, volver a exportarla falla
/// con `error` y deja un único error que nombra el paso.
fn assert_retry_mismatch_logged(
    request: WrittenRequest,
    bytes: Vec<u8>,
    step: &str,
    error: sealedlines_protocol::Error,
) {
    let WrittenRequest {
        temp,
        mut vault,
        id,
        operation_id,
        ..
    } = request;
    vault
        .connection
        .execute("UPDATE outbox SET bytes=?1", [bytes])
        .unwrap();
    let copy = temp.path().join("copy.slines");
    let (result, events) =
        capture_all(|| retry_export(&mut vault, &id, &operation_id, Some(Output::File(&copy))));
    assert_eq!(result, Err(AppError::Protocol(error)), "{step}");
    assert!(!copy.exists());
    let high = loud(&events);
    assert_eq!(high.len(), 1, "{step}: {high:?}");
    assert_eq!(high[0]["level"], "ERROR");
    assert_eq!(high[0]["event_name"], "delivery.retry_mismatch");
    assert_eq!(high[0]["mode"], "viewer");
    assert_eq!(high[0]["step"], step);
    assert_eq!(high[0]["error_code"], error.code());
    for event in &events {
        assert!(!event.to_string().contains(&id));
        assert!(!event.to_string().contains("[redacted]"), "{event}");
    }
}

#[test]
fn log_stored_request_that_is_not_a_document_is_one_error_at_document() {
    let _serial = TEST_LOCK.lock();
    assert_retry_mismatch_logged(
        written_request(),
        b"{}".to_vec(),
        "document",
        sealedlines_protocol::Error::Format,
    );
}

#[test]
fn log_stored_request_replaced_by_the_delivery_is_one_error_at_slot() {
    let _serial = TEST_LOCK.lock();
    let request = written_request();
    let case = &request.case;
    let snapshot: Value = serde_json::from_slice(&case.snapshot().unwrap()).unwrap();
    let initial = snapshot["initial"].as_str().unwrap().as_bytes().to_vec();
    assert_retry_mismatch_logged(
        request,
        initial,
        "slot",
        sealedlines_protocol::Error::Format,
    );
}

/// Una petición válida para la misma posición, pero no la reservada.
#[test]
fn log_stored_request_replaced_by_another_for_its_position_is_one_error_at_state() {
    let _serial = TEST_LOCK.lock();
    let request = written_request();
    let first = &request.first;
    let mut other: Value = serde_json::from_slice(&std::fs::read(first).unwrap()).unwrap();
    other["requestId"] = uuid::Uuid::new_v4().to_string().into();
    let other = serde_json::to_vec(&other).unwrap();
    assert_retry_mismatch_logged(
        request,
        other,
        "state",
        sealedlines_protocol::Error::RequestMismatch,
    );
}

/// Emisión cuyo archivo se escribe pero cuya anotación falla. Devuelve la
/// ruta escrita, el resultado y los eventos; el almacén queda escribible.
fn unmarked_initial(
    vault: &mut SourceVault,
    root: &Path,
) -> (std::path::PathBuf, ExportResult, Vec<Value>) {
    let draft = synthetic_source();
    let preview = draft.preview_initial_now(&[2]).unwrap();
    vault.connection.execute_batch("CREATE TRIGGER synthetic_mark_failure BEFORE UPDATE ON outbox BEGIN SELECT RAISE(FAIL,'synthetic'); END;").unwrap();
    let first = root.join("initial.slines");
    let (result, events) = capture(|| {
        commit_initial(vault, draft, preview, Some(Output::File(&first)), false).unwrap()
    });
    vault
        .connection
        .execute_batch("DROP TRIGGER synthetic_mark_failure;")
        .unwrap();
    (first, result, events)
}

/// El archivo se escribe pero la anotación falla: queda pendiente.
#[test]
fn log_export_written_but_not_marked_is_pending_with_step_and_cause() {
    let _serial = TEST_LOCK.lock();
    let (temp, _path, mut vault) = source_vault();
    let (first, result, events) = unmarked_initial(&mut vault, temp.path());
    let ExportResult::Pending { .. } = result else {
        panic!("La salida debe quedar pendiente");
    };
    assert!(first.exists());
    assert_clean(&events);
    let pending = named(&events, "delivery.pending");
    assert_eq!(pending.len(), 1);
    assert_eq!(pending[0]["level"], "WARN");
    assert_eq!(pending[0]["step"], "mark_written");
    assert_eq!(pending[0]["error_code"], "VAULT_WRITE");
    let cause = named(&events, "vault.write_failed");
    assert_eq!(cause.len(), 1);
    assert_eq!(cause[0]["step"], "mark_written");
    assert_eq!(cause[0]["error_type"], "ConstraintViolation");
    assert!(named(&events, "delivery.written").is_empty());
}

/// La salida reservada ya no es la que el caso emitiría: defecto de integridad.
#[test]
fn log_reserved_output_that_was_altered_is_one_error_and_writes_no_file() {
    let _serial = TEST_LOCK.lock();
    let (temp, _path, mut vault) = source_vault();
    let (_, result, _) = unmarked_initial(&mut vault, temp.path());
    let ExportResult::Pending { receipt_id: id, .. } = result else {
        panic!("La salida debe quedar pendiente");
    };
    let (vault, root, id) = (&mut vault, temp.path(), id.as_str());
    vault
        .connection
        .execute("UPDATE outbox SET bytes=x'7b7d'", [])
        .unwrap();
    let copy = root.join("copy.slines");
    let (result, events) =
        capture(|| retry_export(vault, id, "initial", Some(Output::File(&copy))));
    assert_eq!(
        result,
        Err(sealedlines_app::AppError::Protocol(
            sealedlines_protocol::Error::Profile
        ))
    );
    assert!(!copy.exists());
    assert_clean(&events);
    let mismatch = named(&events, "delivery.retry_mismatch");
    assert_eq!(mismatch.len(), 1);
    assert_eq!(mismatch[0]["level"], "ERROR");
    assert_eq!(mismatch[0]["mode"], "source");
    assert_eq!(mismatch[0]["step"], "state");
    assert_eq!(mismatch[0]["error_code"], "PROTO_PROFILE");
    assert_eq!(at_level(&events, "ERROR"), 1);
    assert!(named(&events, "delivery.written").is_empty());
    for event in &events {
        assert!(!event.to_string().contains(id));
    }
}
