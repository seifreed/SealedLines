//! Fallos del motor al guardar y al leer expedientes: cada uno consta una
//! vez, con el paso en que ocurrió, y no pasa por otro rechazo.
use super::*;

/// Almacén del lector con el expediente sintético guardado.
fn stored_viewer() -> (tempfile::TempDir, ViewerVault, ViewerCase) {
    let temp = private_temp();
    let (vault, viewer) = viewer_vault(&temp.path().join("viewer.db"));
    (temp, vault, viewer)
}

/// El único evento de `events`, que debe llamarse `name`: su paso y su nivel.
fn only<'a>(events: &'a [Value], name: &str) -> (&'a str, &'a str) {
    assert_eq!(events.len(), 1, "{events:?}");
    assert_eq!(events[0]["event_name"], name);
    (
        events[0]["step"].as_str().unwrap(),
        events[0]["level"].as_str().unwrap(),
    )
}

/// Sin la tabla de expedientes, guardar falla al mirar lo que había.
#[test]
fn log_save_that_cannot_read_the_stored_case_names_that_step() {
    let _serial = TEST_LOCK.lock();
    let (_temp, mut vault, viewer) = stored_viewer();
    vault.connection.execute_batch("DROP TABLE cases;").unwrap();
    let (result, events) = capture(|| vault.save_viewer(&viewer, None));
    assert_eq!(result, Err(VaultError::Write));
    assert_eq!(only(&events, "vault.write_failed"), ("read_case", "ERROR"));
}

/// Con una transacción ya abierta en la conexión no se puede empezar otra.
#[test]
fn log_save_that_cannot_begin_its_transaction_names_that_step() {
    let _serial = TEST_LOCK.lock();
    let (_temp, mut vault, viewer) = stored_viewer();
    vault.connection.execute_batch("BEGIN;").unwrap();
    let (result, events) = capture(|| vault.save_viewer(&viewer, None));
    assert_eq!(result, Err(VaultError::Write));
    assert_eq!(only(&events, "vault.write_failed"), ("begin", "ERROR"));
}

/// Otra conexión que está leyendo deja escribir pero no confirmar: el fallo
/// es del último paso, y lo guardado sigue como estaba.
#[test]
fn log_save_that_cannot_commit_names_that_step_and_keeps_what_was_stored() {
    let _serial = TEST_LOCK.lock();
    let (temp, mut vault, viewer) = stored_viewer();
    let id = viewer.receipt_id();
    let mut changed = vault.load_viewer(id).unwrap();
    assert_eq!(changed.compare_receipt(id), Comparison::Matched);
    let reader = crate::test_support::raw_connection(
        &temp.path().join("viewer.db"),
        "frase sintética exclusiva de las pruebas",
    )
    .unwrap();
    reader.execute_batch("BEGIN;").unwrap();
    let rows: u32 = reader
        .query_row("SELECT count(*) FROM cases", [], |r| r.get(0))
        .unwrap();
    assert_eq!(rows, 1);
    let (result, events) = capture(|| vault.save_viewer(&changed, None));
    assert_eq!(result, Err(VaultError::Write));
    assert_eq!(only(&events, "vault.write_failed"), ("commit", "ERROR"));
    assert_eq!(events[0]["error_type"], "DatabaseBusy");
    reader.execute_batch("ROLLBACK;").unwrap();
    assert_eq!(stored_comparison(&vault, id), viewer.comparison());
}

/// La misma instantánea con otra revisión en la fila no es «repetir la
/// escritura»: lo guardado cambió desde que se cargó.
#[test]
fn save_of_the_same_state_over_a_row_with_another_revision_is_stale() {
    let _serial = TEST_LOCK.lock();
    let (_temp, mut vault, viewer) = stored_viewer();
    vault
        .connection
        .execute_batch("UPDATE cases SET revision=revision+5;")
        .unwrap();
    let (result, events) = capture(|| vault.save_viewer(&viewer, None));
    assert_eq!(result, Err(VaultError::Write));
    assert_eq!(events.len(), 1, "{events:?}");
    assert_eq!(events[0]["event_name"], "vault.stale_write");
}

/// Un fallo del motor al leer un expediente no es «no está»: es un fallo de
/// lectura, con su paso.
#[test]
fn log_load_that_the_engine_refuses_is_a_read_failure_and_not_a_missing_case() {
    let _serial = TEST_LOCK.lock();
    let (_temp, vault, viewer) = stored_viewer();
    vault.connection.execute_batch("DROP TABLE cases;").unwrap();
    let (result, events) = capture(|| vault.load_viewer(viewer.receipt_id()).map(|_| ()));
    assert_eq!(result, Err(VaultError::Open));
    assert_eq!(only(&events, "vault.read_failed"), ("case", "ERROR"));
}

/// El estado guardado bajo un recibo que no es el suyo no se entrega.
#[test]
fn log_case_stored_under_another_receipt_is_one_integrity_error() {
    let _serial = TEST_LOCK.lock();
    let (_temp, vault, _viewer) = stored_viewer();
    vault
        .connection
        .execute_batch("UPDATE cases SET receipt_id='recibo-sintetico-ajeno';")
        .unwrap();
    let (result, events) = capture_all(|| vault.load_viewer("recibo-sintetico-ajeno").map(|_| ()));
    assert_eq!(result, Err(VaultError::Open));
    let high = loud(&events);
    assert_eq!(high.len(), 1, "{high:?}");
    assert_eq!(high[0]["event_name"], "vault.integrity_failure");
    assert_eq!(high[0]["step"], "id");
}

/// Una revisión guardada que no es un número de revisión no se entrega. El
/// esquema la impide; se escribe saltándose sus comprobaciones, como quedaría
/// en un archivo alterado.
#[test]
fn log_case_with_a_negative_revision_is_one_integrity_error() {
    let _serial = TEST_LOCK.lock();
    let (_temp, vault, viewer) = stored_viewer();
    vault
        .connection
        .execute_batch("PRAGMA ignore_check_constraints=ON; UPDATE cases SET revision=-1;")
        .unwrap();
    let (result, events) = capture(|| vault.load_viewer(viewer.receipt_id()).map(|_| ()));
    assert_eq!(result, Err(VaultError::Open));
    assert_eq!(
        only(&events, "vault.integrity_failure"),
        ("revision", "ERROR")
    );
}

/// Los fallos del motor en las consultas del índice dicen cuál era.
#[test]
fn log_index_queries_that_the_engine_refuses_name_their_step() {
    let _serial = TEST_LOCK.lock();
    let (_temp, mut vault, viewer) = stored_viewer();
    let id = viewer.receipt_id();
    vault.connection.execute_batch("DROP TABLE cases;").unwrap();
    let (result, events) = capture(|| vault.list_cases(0).map(|_| ()));
    assert_eq!(result, Err(VaultError::Open));
    assert_eq!(only(&events, "vault.read_failed"), ("list_cases", "ERROR"));
    let (result, events) = capture(|| vault.contains_case(id));
    assert_eq!(result, Err(VaultError::Open));
    assert_eq!(
        only(&events, "vault.read_failed"),
        ("contains_case", "ERROR")
    );
    let (result, events) = capture(|| vault.delete_case(id));
    assert_eq!(result, Err(VaultError::Write));
    assert_eq!(
        only(&events, "vault.write_failed"),
        ("delete_case", "ERROR")
    );
}
