//! Registro de lo ya guardado: estado dañado, borrado y exportación repetida.
use super::*;

/// Aprobar confirmando que todo el tramo quedará visible.
const APPROVE_ALL: Decision = Decision::Approve { confirm_all: true };

/// Solo avisos y errores, de cualquier componente.
fn loud(events: &[Value]) -> Vec<&Value> {
    events
        .iter()
        .filter(|e| e["level"] == "WARN" || e["level"] == "ERROR")
        .collect()
}

fn stored_state(vault: &Vault) -> Vec<u8> {
    vault
        .connection
        .query_row("SELECT state FROM cases", [], |r| r.get(0))
        .unwrap()
}

/// El mismo estado guardado, con un carácter de la firma de la entrega cambiado.
fn with_altered_signature(stored: &[u8]) -> Vec<u8> {
    let mut snapshot: Value = serde_json::from_slice(stored).unwrap();
    let initial = snapshot["initial"].as_str().unwrap().to_owned();
    let mut envelope: Value = serde_json::from_str(&initial).unwrap();
    let delivery = envelope["delivery"].as_str().unwrap().to_owned();
    let cut = delivery.len() - 12;
    let flipped = if delivery.as_bytes()[cut] == b'A' {
        "B"
    } else {
        "A"
    };
    let (before, after) = delivery.split_at(cut);
    let after: String = after.chars().skip(1).collect();
    envelope["delivery"] = format!("{before}{flipped}{after}").into();
    snapshot["initial"] = serde_json::to_string(&envelope).unwrap().into();
    serde_json::to_vec(&snapshot).unwrap()
}

/// Lector: estado ilegible y entrega guardada con la firma alterada.
fn assert_corrupted_viewer_case_logged(root: &Path) {
    let mut vault = Vault::create(&root.join("viewer.db"), Mode::Viewer, phrase()).unwrap();
    let case = synthetic_viewer();
    let id = case.receipt_id().to_owned();
    vault.save_viewer(&case, None).unwrap();
    let altered = with_altered_signature(&stored_state(&vault));
    for (state, step, code) in [
        (vec![0], "snapshot_json", "PROTO_FORMAT"),
        (altered, "initial_verify", "PROTO_SIGNATURE"),
    ] {
        vault
            .connection
            .execute("UPDATE cases SET state=?1", [state])
            .unwrap();
        let (result, events) = capture_all(|| vault.load_viewer(&id).map(|_| ()));
        assert_eq!(result, Err(VaultError::Open), "{step}");
        let high = loud(&events);
        assert_eq!(high.len(), 1, "{step}: {high:?}");
        assert_eq!(high[0]["level"], "ERROR");
        assert_eq!(high[0]["event_name"], "case.restore_failed");
        assert_eq!(high[0]["step"], step);
        assert_eq!(high[0]["error_code"], code);
        let seen = named(&events, "vault.integrity_failure");
        assert_eq!(seen.len(), 1);
        assert_eq!(seen[0]["level"], "DEBUG");
        assert_eq!(seen[0]["error_code"], code);
        for rejected in named(&events, "signature.rejected") {
            assert_eq!(rejected["level"], "DEBUG");
        }
        assert!(named(&events, "case.load").is_empty());
    }
    vault.lock();
}

/// Fuente: la entrega inicial guardada deja de verificar.
fn assert_corrupted_source_case_logged(root: &Path) {
    let mut vault = Vault::create(&root.join("source.db"), Mode::Source, phrase()).unwrap();
    let mut source = issue_v1(frozen(&[("A", "Uno ficticio")]), "Prueba".into()).unwrap();
    source
        .decide_now(source.preview_initial_now(&[1]).unwrap(), APPROVE_ALL)
        .unwrap()
        .unwrap();
    let id = source.receipt_id().to_owned();
    vault.save_source(&source, None).unwrap();
    let stored = stored_state(&vault);
    vault
        .connection
        .execute(
            "UPDATE cases SET state=?1",
            [with_altered_signature(&stored)],
        )
        .unwrap();
    let (result, events) = capture_all(|| vault.load_source(&id).map(|_| ()));
    assert_eq!(result, Err(VaultError::Open));
    let high = loud(&events);
    assert_eq!(high.len(), 1, "{high:?}");
    assert_eq!(high[0]["level"], "ERROR");
    assert_eq!(high[0]["event_name"], "case.restore_failed");
    assert_eq!(high[0]["component"], "source");
    let rejected = named(&events, "signature.rejected");
    assert!(!rejected.is_empty());
    assert!(rejected.iter().all(|e| e["level"] == "DEBUG"));
    // El almacén sigue siendo quien detecta lo que solo él puede ver.
    vault
        .connection
        .execute("UPDATE cases SET state=?1, revision=revision+5", [stored])
        .unwrap();
    let (result, events) = capture_all(|| vault.load_source(&id).map(|_| ()));
    assert_eq!(result, Err(VaultError::Open));
    let high = loud(&events);
    assert_eq!(high.len(), 1, "{high:?}");
    assert_eq!(high[0]["level"], "ERROR");
    assert_eq!(high[0]["event_name"], "vault.integrity_failure");
    assert_eq!(high[0]["step"], "revision");
}

#[test]
fn log_corrupted_stored_case_is_one_error_and_no_security_warning() {
    let _serial = TEST_LOCK.lock();
    let temp = private_temp();
    assert_corrupted_viewer_case_logged(temp.path());
    assert_corrupted_source_case_logged(temp.path());
}

#[test]
fn log_stored_request_failing_its_checks_is_one_error() {
    let _serial = TEST_LOCK.lock();
    use crate::tests::compose::{make_request, retry_export};
    use sealedlines_app::{AppError, ExportResult, Output};
    let temp = private_temp();
    let mut vault = Vault::create(&temp.path().join("viewer.db"), Mode::Viewer, phrase()).unwrap();
    let case = synthetic_viewer();
    let id = case.receipt_id().to_owned();
    vault.save_viewer(&case, None).unwrap();
    let first = temp.path().join("request.slines");
    let ExportResult::Written { operation_id, .. } =
        make_request(&mut vault, &id, 1, Some(Output::File(&first))).unwrap()
    else {
        panic!("La petición debe quedar escrita");
    };
    let snapshot: Value = serde_json::from_slice(&case.snapshot().unwrap()).unwrap();
    let initial = snapshot["initial"].as_str().unwrap().as_bytes().to_vec();
    // Una petición válida para la misma posición, pero no la reservada.
    let mut other: Value = serde_json::from_slice(&std::fs::read(&first).unwrap()).unwrap();
    other["requestId"] = uuid::Uuid::new_v4().to_string().into();
    let other = serde_json::to_vec(&other).unwrap();
    for (bytes, step, error) in [
        (
            b"{}".to_vec(),
            "document",
            sealedlines_protocol::Error::Format,
        ),
        (initial, "slot", sealedlines_protocol::Error::Format),
        (other, "state", sealedlines_protocol::Error::RequestMismatch),
    ] {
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
}

#[test]
fn log_delete_announces_only_a_real_deletion() {
    let _serial = TEST_LOCK.lock();
    let temp = private_temp();
    let mut vault = Vault::create(&temp.path().join("viewer.db"), Mode::Viewer, phrase()).unwrap();
    let case = synthetic_viewer();
    let id = case.receipt_id().to_owned();
    vault.save_viewer(&case, None).unwrap();
    let ((), events) = capture(|| vault.delete_case_with(&id, true).unwrap());
    assert_clean(&events);
    assert_eq!(events.len(), 1);
    assert_eq!(events[0]["event_name"], "case.delete");
    assert_eq!(events[0]["level"], "INFO");
    assert_eq!(events[0]["rows"], 1);
    // La confirmación es una regla del caso de uso: el almacén ya no la ve.
    assert!(events[0].get("confirmed").is_none());
    // Repetirlo no borra nada y no lo anuncia.
    let ((), events) = capture(|| vault.delete_case_with(&id, true).unwrap());
    assert_clean(&events);
    assert_eq!(events.len(), 1);
    assert_eq!(events[0]["event_name"], "case.not_found");
    assert_eq!(events[0]["level"], "WARN");
    assert_eq!(events[0]["step"], "delete");
    assert!(!events[0].to_string().contains(&id));
}

/// La salida reservada ya no es la que el caso emitiría: defecto de integridad.
fn assert_tampered_outbox_logged(vault: &mut Vault, root: &Path, id: &str) {
    use crate::tests::compose::retry_export;
    use sealedlines_app::Output;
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

#[test]
fn log_export_unmarked_and_tampered_outbox() {
    let _serial = TEST_LOCK.lock();
    use crate::tests::compose::commit_initial;
    use sealedlines_app::{ExportResult, Output};
    let temp = private_temp();
    let mut vault = Vault::create(&temp.path().join("source.db"), Mode::Source, phrase()).unwrap();
    let draft = synthetic_source();
    let preview = draft.preview_initial_now(&[2]).unwrap();
    // El archivo se escribe pero la anotación falla: queda pendiente.
    vault.connection.execute_batch("CREATE TRIGGER synthetic_mark_failure BEFORE UPDATE ON outbox BEGIN SELECT RAISE(FAIL,'synthetic'); END;").unwrap();
    let first = temp.path().join("initial.slines");
    let (result, events) = capture(|| {
        commit_initial(
            &mut vault,
            draft,
            preview,
            Some(Output::File(&first)),
            false,
        )
        .unwrap()
    });
    let ExportResult::Pending { receipt_id: id, .. } = result else {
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
    vault
        .connection
        .execute_batch("DROP TRIGGER synthetic_mark_failure;")
        .unwrap();
    assert_tampered_outbox_logged(&mut vault, temp.path(), &id);
}
