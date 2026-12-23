//! Registro de la migración del esquema.
use super::*;

/// Almacén del lector cerrado y devuelto al esquema 2: sin la tabla de salidas.
fn store_at_schema_two() -> (tempfile::TempDir, std::path::PathBuf) {
    let temp = private_temp();
    let path = temp.path().join("viewer.db");
    let vault = Vault::create(&path, Mode::Viewer, phrase()).unwrap();
    vault
        .connection
        .execute_batch("DROP TABLE outbox; PRAGMA user_version=2;")
        .unwrap();
    vault.lock();
    (temp, path)
}

#[test]
fn log_migration_on_open_reports_schema_versions_and_duration() {
    let _serial = TEST_LOCK.lock();
    let (_temp, path) = store_at_schema_two();
    let (_vault, events) = capture(|| Vault::unlock(&path, Mode::Viewer, phrase()).unwrap());
    assert_clean(&events);
    let migrated = named(&events, "vault.migrate");
    assert_eq!(migrated.len(), 1);
    assert_eq!(migrated[0]["level"], "INFO");
    assert_eq!(migrated[0]["schema_from"], 2);
    assert_eq!(migrated[0]["schema_to"], 3);
    assert!(migrated[0]["duration_ms"].is_u64());
    assert_eq!(named(&events, "vault.open")[0]["version"], 2);
}

/// Ya al día: no hay nada que anunciar.
#[test]
fn log_migration_of_a_store_already_current_is_silent() {
    let _serial = TEST_LOCK.lock();
    let (_temp, path) = store_at_schema_two();
    let mut vault = Vault::unlock(&path, Mode::Viewer, phrase()).unwrap();
    let (result, events) = capture(|| vault.migrate(vault.stored_schema().unwrap()));
    assert_eq!(result, Ok(()));
    assert!(events.is_empty());
}

/// Migración imposible: la tabla ya existe y la transacción se revierte.
#[test]
fn log_migration_that_fails_is_one_error_with_step_versions_and_kind() {
    let _serial = TEST_LOCK.lock();
    let (_temp, path) = store_at_schema_two();
    let mut vault = Vault::unlock(&path, Mode::Viewer, phrase()).unwrap();
    vault
        .connection
        .execute_batch("PRAGMA user_version=1;")
        .unwrap();
    let (result, events) = capture(|| vault.migrate(vault.stored_schema().unwrap()));
    assert_eq!(result, Err(VaultError::Write));
    assert_clean(&events);
    assert_eq!(events.len(), 1);
    let failed = named(&events, "vault.migrate_failed");
    assert_eq!(failed[0]["level"], "ERROR");
    assert_eq!(failed[0]["step"], "cases");
    assert_eq!(failed[0]["schema_from"], 1);
    assert_eq!(failed[0]["schema_to"], 3);
    assert_eq!(failed[0]["error_type"], "Unknown");
}
