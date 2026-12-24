//! Registro de guardar expedientes: escrituras, conflictos y fallos del soporte.
use super::*;
use sealedlines_protocol::test_support::TestEntropy;

/// Almacén del lector recién creado, con el expediente sintético guardado.
fn stored_viewer() -> (tempfile::TempDir, ViewerVault, ViewerCase) {
    let temp = private_temp();
    let (vault, viewer) = viewer_vault(&temp.path().join("viewer.db"));
    (temp, vault, viewer)
}

/// Guarda otra vez el expediente con una petición hecha. Devuelve la copia
/// que llegó a guardarse.
fn saved_with_request(vault: &mut ViewerVault, id: &str) -> ViewerCase {
    let mut first = vault.load_viewer(id).unwrap();
    first.make_request(1, &mut TestEntropy).unwrap();
    vault.save_viewer(&first, None).unwrap();
    first
}

#[test]
fn log_save_is_one_debug_event() {
    let _serial = TEST_LOCK.lock();
    let temp = private_temp();
    let mut vault = ViewerVault::create(&temp.path().join("viewer.db"), phrase()).unwrap();
    let viewer = &synthetic_viewer();
    let ((), events) = capture(|| vault.save_viewer(viewer, None).unwrap());
    assert_clean(&events);
    let saved = named(&events, "vault.save");
    assert_eq!(saved[0]["level"], "DEBUG");
    assert_eq!(saved[0]["revision"], viewer.revision());
    assert!(saved[0]["bytes"].as_u64().unwrap() > 0);
}

#[test]
fn log_stale_write_is_a_warning() {
    let _serial = TEST_LOCK.lock();
    let (_temp, mut vault, viewer) = stored_viewer();
    let id = viewer.receipt_id();
    let mut stale = vault.load_viewer(id).unwrap();
    saved_with_request(&mut vault, id);
    assert_eq!(stale.compare_receipt(id), Comparison::Matched);
    let (result, events) = capture(|| vault.save_viewer(&stale, None));
    assert_eq!(result, Err(VaultError::Write));
    assert_clean(&events);
    assert_eq!(events.len(), 1);
    let stale_write = named(&events, "vault.stale_write");
    assert_eq!(stale_write[0]["level"], "WARN");
    assert_eq!(stale_write[0]["revision"], stale.revision());
    assert_eq!(stale_write[0]["error_code"], "VAULT_WRITE");
}

/// Misma operación con otros bytes: conflicto de la salida reservada.
#[test]
fn log_outbox_conflict_is_an_error() {
    let _serial = TEST_LOCK.lock();
    let (_temp, mut vault, viewer) = stored_viewer();
    let id = viewer.receipt_id();
    let first = &saved_with_request(&mut vault, id);
    let vault = &mut vault;
    assert_eq!(id, first.receipt_id());
    let (result, events) = capture(|| {
        save_raw_output(vault, first, "op", b"uno").unwrap();
        save_raw_output(vault, first, "op", b"dos")
    });
    assert_eq!(result, Err(VaultError::Write));
    assert_clean(&events);
    let conflict = named(&events, "outbox.conflict");
    assert_eq!(conflict.len(), 1);
    assert_eq!(conflict[0]["level"], "ERROR");
    assert_eq!(at_level(&events, "ERROR"), 1);
}

/// Restricción incumplida: rechazo previsto, con el código de SQLite.
#[test]
fn log_constraint_violation_is_a_warning_with_its_sql_code() {
    let _serial = TEST_LOCK.lock();
    let (_temp, mut vault, viewer) = stored_viewer();
    let id = viewer.receipt_id();
    let first = &mut saved_with_request(&mut vault, id);
    vault.connection.execute_batch("CREATE TRIGGER synthetic_write_failure BEFORE UPDATE ON cases BEGIN SELECT RAISE(FAIL,'TEXTO_DEL_MOTOR'); END;").unwrap();
    assert_eq!(first.compare_receipt(id), Comparison::Matched);
    let (result, events) = capture(|| vault.save_viewer(first, None));
    assert_eq!(result, Err(VaultError::Write));
    assert_clean(&events);
    assert_eq!(events.len(), 1);
    let failed = named(&events, "vault.write_failed");
    assert_eq!(failed[0]["level"], "WARN");
    assert_eq!(failed[0]["step"], "write_case");
    assert_eq!(failed[0]["error_type"], "ConstraintViolation");
    assert!(!failed[0].to_string().contains("TEXTO_DEL_MOTOR"));
}

/// Disco lleno real: el código queda visible y es un error.
#[test]
fn log_disk_full_is_an_error_with_its_sql_code() {
    let _serial = TEST_LOCK.lock();
    let (_temp, vault, _viewer) = stored_viewer();
    let pages: u32 = vault
        .connection
        .query_row("PRAGMA page_count", [], |row| row.get(0))
        .unwrap();
    vault
        .connection
        .execute_batch(&format!(
            "CREATE TABLE probe(value BLOB NOT NULL); PRAGMA max_page_count={};",
            pages + 1
        ))
        .unwrap();
    let full = vault
        .connection
        .execute("INSERT INTO probe VALUES(zeroblob(4194304))", [])
        .unwrap_err();
    let (result, events) = capture(|| {
        Failure::Write {
            step: "commit",
            cause: &full,
        }
        .reported()
    });
    assert_eq!(result, VaultError::Write);
    assert_clean(&events);
    assert_eq!(events[0]["level"], "ERROR");
    assert_eq!(events[0]["event_name"], "vault.write_failed");
    assert_eq!(events[0]["error_type"], "DiskFull");
    assert_eq!(events[0]["step"], "commit");
}

#[test]
fn log_case_load_is_a_debug_event_with_the_mode() {
    let _serial = TEST_LOCK.lock();
    let (_temp, vault, viewer) = stored_viewer();
    let id = viewer.receipt_id();
    let (loaded, events) = capture(|| vault.load_viewer(id).map(|_| ()));
    assert_eq!(loaded, Ok(()));
    assert_eq!(named(&events, "case.load")[0]["level"], "DEBUG");
    assert_eq!(named(&events, "case.load")[0]["mode"], "viewer");
}

/// Integridad: revisión que no corresponde.
#[test]
fn log_revision_that_is_not_the_one_of_the_case_is_one_integrity_failure_at_revision() {
    let _serial = TEST_LOCK.lock();
    let (_temp, vault, viewer) = stored_viewer();
    let id = viewer.receipt_id();
    vault
        .connection
        .execute(
            "UPDATE cases SET revision=revision+5 WHERE receipt_id=?1",
            [id],
        )
        .unwrap();
    let (result, events) = capture(|| vault.load_viewer(id).map(|_| ()));
    assert_eq!(result, Err(VaultError::Open));
    assert_clean(&events);
    assert_eq!(events.len(), 1);
    assert_eq!(events[0]["event_name"], "vault.integrity_failure");
    assert_eq!(events[0]["step"], "revision");
}

/// Integridad: estado ilegible.
#[test]
fn log_illegible_state_is_one_integrity_failure_at_restore_without_the_receipt() {
    let _serial = TEST_LOCK.lock();
    let (_temp, vault, viewer) = stored_viewer();
    let id = viewer.receipt_id();
    vault
        .connection
        .execute("UPDATE cases SET state=x'00' WHERE receipt_id=?1", [id])
        .unwrap();
    let (result, events) = capture(|| vault.load_viewer(id).map(|_| ()));
    assert_eq!(result, Err(VaultError::Open));
    assert_clean(&events);
    assert_eq!(events.len(), 1);
    let integrity = named(&events, "vault.integrity_failure");
    assert_eq!(integrity[0]["level"], "DEBUG");
    assert_eq!(integrity[0]["step"], "restore");
    assert_eq!(integrity[0]["error_code"], "PROTO_FORMAT");
    for event in &events {
        assert!(!event.to_string().contains(id));
    }
}
