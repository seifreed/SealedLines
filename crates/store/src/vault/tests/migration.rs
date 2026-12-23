//! Migración del esquema: conserva los expedientes, se revierte si falla y reconstruye lo que falta.
use super::*;

/// Almacén del lector con un expediente guardado y devuelto al esquema 2:
/// sin la tabla de salidas.
fn store_at_schema_two(path: &Path) -> (Vault, ViewerCase) {
    let (vault, viewer) = viewer_vault(path);
    vault
        .connection
        .execute_batch("DROP TABLE outbox; PRAGMA user_version=2;")
        .unwrap();
    (vault, viewer)
}

#[test]
fn v21_migration_keeps_the_stored_cases() {
    let _serial = TEST_LOCK.lock();
    let temp = private_temp();
    let (mut vault, viewer) = store_at_schema_two(&temp.path().join("viewer.db"));
    let id = viewer.receipt_id();
    vault.migrate(vault.stored_schema().unwrap()).unwrap();
    assert_eq!(stored_comparison(&vault, id), Comparison::Pending);
}

#[test]
fn v21_case_with_an_illegible_stored_state_is_not_opened() {
    let _serial = TEST_LOCK.lock();
    let temp = private_temp();
    let (vault, viewer) = viewer_vault(&temp.path().join("viewer.db"));
    let id = viewer.receipt_id();
    vault
        .connection
        .execute("UPDATE cases SET state=x'00' WHERE receipt_id=?1", [id])
        .unwrap();
    assert!(matches!(vault.load_viewer(id), Err(VaultError::Open)));
}

/// La tabla que la migración crearía ya existe: falla y no deja la versión
/// a medias.
#[test]
fn v21_migration_that_fails_is_rolled_back_to_the_stored_version() {
    let _serial = TEST_LOCK.lock();
    let temp = private_temp();
    let (mut vault, _viewer) = viewer_vault(&temp.path().join("viewer.db"));
    vault
        .connection
        .execute_batch("PRAGMA user_version=1;")
        .unwrap();
    assert!(matches!(
        vault.migrate(vault.stored_schema().unwrap()),
        Err(VaultError::Write)
    ));
    assert_eq!(user_version(&vault), 1);
}

#[test]
fn v21_store_without_its_tables_is_rebuilt_empty_and_current_on_unlock() {
    let _serial = TEST_LOCK.lock();
    let temp = private_temp();
    let path = temp.path().join("viewer.db");
    let (vault, _viewer) = viewer_vault(&path);
    vault
        .connection
        .execute_batch("DROP TABLE outbox; DROP TABLE cases; PRAGMA user_version=1;")
        .unwrap();
    vault.lock();
    let vault = Vault::unlock(&path, Mode::Viewer, phrase()).unwrap();
    assert!(vault.list_cases(0).unwrap().is_empty());
    assert_eq!(user_version(&vault), 3);
}
