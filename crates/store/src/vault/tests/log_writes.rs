//! Registro de guardar expedientes: escrituras, conflictos y fallos del soporte.
use super::*;

fn assert_save_logged(vault: &mut Vault, viewer: &ViewerCase) {
    let ((), events) = capture(|| vault.save_viewer(viewer, None).unwrap());
    assert_clean(&events);
    let saved = named(&events, "vault.save");
    assert_eq!(saved[0]["level"], "DEBUG");
    assert_eq!(saved[0]["revision"], viewer.revision());
    assert!(saved[0]["bytes"].as_u64().unwrap() > 0);
}

/// Devuelve la copia del caso que sí llegó a guardarse.
fn assert_stale_write_logged(vault: &mut Vault, id: &str) -> ViewerCase {
    let mut first = vault.load_viewer(id).unwrap();
    let mut stale = vault.load_viewer(id).unwrap();
    first.make_request(1).unwrap();
    vault.save_viewer(&first, None).unwrap();
    stale.compare_receipt(id).unwrap();
    let (result, events) = capture(|| vault.save_viewer(&stale, None));
    assert_eq!(result, Err(VaultError::Write));
    assert_clean(&events);
    assert_eq!(events.len(), 1);
    let stale_write = named(&events, "vault.stale_write");
    assert_eq!(stale_write[0]["level"], "WARN");
    assert_eq!(stale_write[0]["revision"], stale.revision());
    assert_eq!(stale_write[0]["error_code"], "VAULT_WRITE");
    first
}

/// Misma operación con otros bytes: conflicto de la salida reservada.
fn assert_outbox_conflict_logged(vault: &mut Vault, id: &str, first: &ViewerCase) {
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
fn assert_constraint_violation_logged(vault: &mut Vault, id: &str, first: &mut ViewerCase) {
    vault.connection.execute_batch("CREATE TRIGGER synthetic_write_failure BEFORE UPDATE ON cases BEGIN SELECT RAISE(FAIL,'TEXTO_DEL_MOTOR'); END;").unwrap();
    first.compare_receipt(id).unwrap();
    let (result, events) = capture(|| vault.save_viewer(first, None));
    assert_eq!(result, Err(VaultError::Write));
    assert_clean(&events);
    assert_eq!(events.len(), 1);
    let failed = named(&events, "vault.write_failed");
    assert_eq!(failed[0]["level"], "WARN");
    assert_eq!(failed[0]["step"], "write_case");
    assert_eq!(failed[0]["error_type"], "ConstraintViolation");
    assert!(!failed[0].to_string().contains("TEXTO_DEL_MOTOR"));
    vault
        .connection
        .execute_batch("DROP TRIGGER synthetic_write_failure;")
        .unwrap();
}

/// Disco lleno real: el código queda visible y es un error.
fn assert_disk_full_logged(vault: &Vault) {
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

/// Integridad: revisión que no corresponde y estado ilegible.
fn assert_integrity_failures_logged(vault: &Vault, id: &str) {
    let (loaded, events) = capture(|| vault.load_viewer(id).map(|_| ()));
    assert_eq!(loaded, Ok(()));
    assert_eq!(named(&events, "case.load")[0]["level"], "DEBUG");
    assert_eq!(named(&events, "case.load")[0]["mode"], "viewer");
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

/// Hasta dónde llega la preparación de una prueba de registro del almacén
/// del lector. Cada paso deja el estado del que parte el siguiente.
#[derive(Clone, Copy, PartialEq, PartialOrd)]
enum Stage {
    Saved,
    StaleWrite,
    OutboxConflict,
    ConstraintViolation,
    DiskFull,
    Integrity,
}

/// Recorre los pasos en orden hasta `last`, comprobando el registro de cada
/// uno. La prueba que nombra un paso es la que responde de él.
fn log_viewer_vault_up_to(last: Stage) {
    let _serial = TEST_LOCK.lock();
    let temp = private_temp();
    let path = temp.path().join("viewer.db");
    let mut vault = Vault::create(&path, Mode::Viewer, phrase()).unwrap();
    let viewer = synthetic_viewer();
    let id = viewer.receipt_id().to_owned();
    let id = id.as_str();
    assert_save_logged(&mut vault, &viewer);
    if last < Stage::StaleWrite {
        return;
    }
    let mut first = assert_stale_write_logged(&mut vault, id);
    if last < Stage::OutboxConflict {
        return;
    }
    assert_outbox_conflict_logged(&mut vault, id, &first);
    if last < Stage::ConstraintViolation {
        return;
    }
    assert_constraint_violation_logged(&mut vault, id, &mut first);
    if last < Stage::DiskFull {
        return;
    }
    assert_disk_full_logged(&vault);
    if last < Stage::Integrity {
        return;
    }
    assert_integrity_failures_logged(&vault, id);
}

#[test]
fn log_save_is_one_debug_event() {
    log_viewer_vault_up_to(Stage::Saved);
}

#[test]
fn log_stale_write_is_a_warning() {
    log_viewer_vault_up_to(Stage::StaleWrite);
}

#[test]
fn log_outbox_conflict_is_an_error() {
    log_viewer_vault_up_to(Stage::OutboxConflict);
}

#[test]
fn log_constraint_violation_is_a_warning_with_its_sql_code() {
    log_viewer_vault_up_to(Stage::ConstraintViolation);
}

#[test]
fn log_disk_full_is_an_error_with_its_sql_code() {
    log_viewer_vault_up_to(Stage::DiskFull);
}

#[test]
fn log_integrity_failures_name_the_failed_step() {
    log_viewer_vault_up_to(Stage::Integrity);
}
