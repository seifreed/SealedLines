//! Registro de lo ya guardado: estado dañado y borrado.
use super::*;

/// Aprobar confirmando que todo el tramo quedará visible.
const APPROVE_ALL: Decision = Decision::Approve { confirm_all: true };

fn stored_state<M: Side>(vault: &Vault<M>) -> Vec<u8> {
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
    let delivery = envelope["delivery"].as_str().unwrap();
    envelope["delivery"] = crate::test_support::with_altered_signature(delivery).into();
    snapshot["initial"] = serde_json::to_string(&envelope).unwrap().into();
    serde_json::to_vec(&snapshot).unwrap()
}

/// El expediente del lector cuyo estado guardado se cambia por `alter` no se
/// abre: un único error de restauración, con su paso y su código.
fn assert_viewer_restore_failure_logged(
    alter: fn(&[u8]) -> Vec<u8>,
    (step, code): (&str, &str),
    rejections: usize,
) {
    let temp = private_temp();
    let mut vault = ViewerVault::create(&temp.path().join("viewer.db"), phrase()).unwrap();
    let case = synthetic_viewer();
    let id = case.receipt_id().to_owned();
    vault.save_viewer(&case, None).unwrap();
    let state = alter(&stored_state(&vault));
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
    // La firma rechazada consta aparte, sin subir de nivel: una vez si el
    // fallo fue de firma y ninguna si el estado ni siquiera se leyó.
    let rejected = named(&events, "signature.rejected");
    assert_eq!(rejected.len(), rejections, "{step}: {rejected:?}");
    for event in rejected {
        assert_eq!(event["level"], "DEBUG");
    }
    assert!(named(&events, "case.load").is_empty());
}

#[test]
fn log_viewer_case_with_an_illegible_state_is_one_error_at_snapshot_json() {
    let _serial = TEST_LOCK.lock();
    assert_viewer_restore_failure_logged(|_| vec![0], ("snapshot_json", "PROTO_FORMAT"), 0);
}

#[test]
fn log_viewer_case_with_an_altered_signature_is_one_error_at_initial_verify() {
    let _serial = TEST_LOCK.lock();
    assert_viewer_restore_failure_logged(
        with_altered_signature,
        ("initial_verify", "PROTO_SIGNATURE"),
        1,
    );
}

/// Almacén de la fuente con un expediente emitido y guardado. Devuelve
/// también su recibo y el estado tal como quedó guardado.
fn stored_source() -> (tempfile::TempDir, SourceVault, String, Vec<u8>) {
    let (temp, _path, mut vault) = source_vault();
    let mut source = issue_v1(frozen(&[("A", "Uno ficticio")]), "Prueba".into()).unwrap();
    source
        .decide_now(source.preview_initial_now(&[1]).unwrap(), APPROVE_ALL)
        .unwrap()
        .unwrap();
    let id = source.receipt_id().to_owned();
    vault.save_source(&source, None).unwrap();
    let stored = stored_state(&vault);
    (temp, vault, id, stored)
}

/// Fuente: la entrega inicial guardada deja de verificar.
#[test]
fn log_source_case_with_an_altered_signature_is_one_error_from_the_source() {
    let _serial = TEST_LOCK.lock();
    let (_temp, vault, id, stored) = stored_source();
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
}

/// El almacén sigue siendo quien detecta lo que solo él puede ver.
#[test]
fn log_source_case_with_a_revision_that_is_not_its_own_is_one_integrity_error() {
    let _serial = TEST_LOCK.lock();
    let (_temp, vault, id, stored) = stored_source();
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

/// Almacén del lector con el expediente sintético guardado.
fn stored_viewer() -> (tempfile::TempDir, ViewerVault, String) {
    let temp = private_temp();
    let (vault, case) = viewer_vault(&temp.path().join("viewer.db"));
    (temp, vault, case.receipt_id().to_owned())
}

#[test]
fn log_delete_of_a_stored_case_is_one_info_event_with_its_rows() {
    let _serial = TEST_LOCK.lock();
    let (_temp, mut vault, id) = stored_viewer();
    let ((), events) = capture(|| vault.delete_case_with(&id, true).unwrap());
    assert_clean(&events);
    assert_eq!(events.len(), 1);
    assert_eq!(events[0]["event_name"], "case.delete");
    assert_eq!(events[0]["level"], "INFO");
    assert_eq!(events[0]["rows"], 1);
    // La confirmación es una regla del caso de uso: el almacén ya no la ve.
    assert!(events[0].get("confirmed").is_none());
}

/// Repetirlo no borra nada y no lo anuncia.
#[test]
fn log_delete_repeated_is_one_warning_that_announces_no_deletion() {
    let _serial = TEST_LOCK.lock();
    let (_temp, mut vault, id) = stored_viewer();
    vault.delete_case_with(&id, true).unwrap();
    let ((), events) = capture(|| vault.delete_case_with(&id, true).unwrap());
    assert_clean(&events);
    assert_eq!(events.len(), 1);
    assert_eq!(events[0]["event_name"], "case.not_found");
    assert_eq!(events[0]["level"], "WARN");
    assert_eq!(events[0]["step"], "delete");
    assert!(!events[0].to_string().contains(&id));
}
