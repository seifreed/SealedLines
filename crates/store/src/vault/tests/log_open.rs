//! Registro de la apertura, la creación, el bloqueo y la migración.
use super::*;

fn sorted_keys(event: &Value) -> Vec<&str> {
    let mut keys: Vec<&str> = event
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    keys.sort_unstable();
    keys
}

#[test]
fn log_create_open_and_close_carry_mode_and_duration() {
    let _serial = TEST_LOCK.lock();
    let temp = private_temp();
    let path = temp.path().join("source.db");
    let ((), events) = capture(|| {
        Vault::create(&path, Mode::Source, phrase()).unwrap().lock();
        Vault::unlock(&path, Mode::Source, phrase()).unwrap().lock();
    });
    assert_clean(&events);
    assert_eq!(at_level(&events, "WARN") + at_level(&events, "ERROR"), 0);
    let created = named(&events, "vault.create");
    assert_eq!(created.len(), 1);
    assert_eq!(created[0]["level"], "INFO");
    assert_eq!(created[0]["mode"], "source");
    assert_eq!(created[0]["schema_to"], 3);
    assert!(created[0]["duration_ms"].is_u64());
    // Un almacén nuevo se construye desde el esquema 1.
    let migrated = named(&events, "vault.migrate");
    assert_eq!(migrated.len(), 1);
    assert_eq!(migrated[0]["schema_from"], 1);
    let opened = named(&events, "vault.open");
    assert_eq!(opened.len(), 1);
    assert_eq!(opened[0]["level"], "INFO");
    assert_eq!(opened[0]["mode"], "source");
    assert_eq!(opened[0]["version"], 3);
    assert!(opened[0]["duration_ms"].is_u64());
    let closed = named(&events, "vault.close");
    assert_eq!(closed.len(), 2, "un cierre por almacén, sin duplicar");
    for event in closed {
        assert_eq!(event["level"], "INFO");
        assert_eq!(event["mode"], "source");
        assert_eq!(
            sorted_keys(event),
            [
                "component",
                "environment",
                "event_name",
                "level",
                "message",
                "mode",
                "service",
                "timestamp"
            ]
        );
    }
    let order: Vec<&str> = events
        .iter()
        .filter_map(|e| e["event_name"].as_str())
        .filter(|name| matches!(*name, "vault.create" | "vault.open" | "vault.close"))
        .collect();
    assert_eq!(
        order,
        ["vault.create", "vault.close", "vault.open", "vault.close"]
    );
}

#[test]
fn log_wrong_phrase_is_a_warning_and_never_an_error() {
    let _serial = TEST_LOCK.lock();
    let temp = private_temp();
    let path = temp.path().join("source.db");
    Vault::create(&path, Mode::Source, phrase()).unwrap().lock();
    let (result, events) = capture(|| {
        Vault::unlock(
            &path,
            Mode::Source,
            phrase_of("otra frase sintética incorrecta"),
        )
        .map(|_| ())
    });
    assert_eq!(result, Err(VaultError::Open));
    assert_clean(&events);
    let rejected = named(&events, "vault.key_rejected");
    assert_eq!(rejected.len(), 1);
    assert_eq!(rejected[0]["level"], "WARN");
    assert_eq!(rejected[0]["mode"], "source");
    assert_eq!(rejected[0]["error_code"], "VAULT_OPEN");
    assert_eq!(rejected[0]["error_type"], "NotADatabase");
    assert_eq!(events.len(), 1, "un único evento por el fallo: {events:?}");
    assert_eq!(at_level(&events, "ERROR"), 0);
    assert!(named(&events, "vault.open").is_empty());
    // Un almacén que no llegó a abrirse no anuncia su cierre.
    assert!(named(&events, "vault.close").is_empty());
}

fn assert_lock_contention_logged(path: &Path) {
    let (result, events) = capture(|| Vault::unlock(path, Mode::Source, phrase()).map(|_| ()));
    assert_eq!(result, Err(VaultError::Locked));
    assert_clean(&events);
    assert_eq!(events.len(), 1);
    let contention = named(&events, "vault.lock_contention");
    assert_eq!(contention[0]["level"], "WARN");
    assert_eq!(contention[0]["reason"], "held");
    assert_eq!(contention[0]["error_code"], "VAULT_LOCKED");
    assert_eq!(contention[0]["error_type"], "WouldBlock");
}

fn assert_mode_mismatch_and_absent_case_logged(vault: &mut Vault) {
    let ((), events) = capture(|| {
        assert_eq!(vault.require(Mode::Viewer), Err(VaultError::Mode));
        assert_eq!(
            vault.delete_case_with("ausente", false),
            Err(AppError::Unconfirmed(Confirmation::DeleteCase))
        );
        assert!(vault.load_source("ausente").is_err());
        vault.delete_case_with("ausente", true).unwrap();
        assert!(vault.list_cases(0).unwrap().is_empty());
    });
    assert_clean(&events);
    assert_eq!(at_level(&events, "ERROR"), 0);
    let mismatch = named(&events, "vault.mode_mismatch");
    assert_eq!(mismatch[0]["level"], "WARN");
    assert_eq!(mismatch[0]["mode"], "source");
    assert_eq!(named(&events, "case.delete_refused")[0]["confirmed"], false);
    // Cargar y borrar un caso ausente: dos avisos y ningún borrado anunciado.
    let absent = named(&events, "case.not_found");
    assert_eq!(absent.len(), 2);
    assert_eq!(absent[0]["level"], "WARN");
    assert_eq!(absent[1]["level"], "WARN");
    assert_eq!(absent[1]["step"], "delete");
    assert!(named(&events, "case.delete").is_empty());
    assert_eq!(at_level(&events, "INFO"), 0);
    let listed = named(&events, "case.list");
    assert_eq!(listed[0]["level"], "TRACE");
    assert_eq!(listed[0]["count"], 0);
}

fn assert_create_and_open_rejections_logged(root: &Path, path: &Path) {
    let (result, events) = capture(|| {
        assert_eq!(
            Vault::create(path, Mode::Source, phrase()).map(|_| ()),
            Err(VaultError::Exists)
        );
        assert_eq!(
            Vault::unlock(&root.join("ausente.db"), Mode::Source, phrase()).map(|_| ()),
            Err(VaultError::Open)
        );
        Vault::unlock(path, Mode::Viewer, phrase()).map(|_| ())
    });
    assert_eq!(result, Err(VaultError::Mode));
    assert_clean(&events);
    assert_eq!(events.len(), 3, "{events:?}");
    assert_eq!(at_level(&events, "WARN"), 3);
    let refused = named(&events, "vault.create_rejected");
    assert_eq!(refused[0]["error_code"], "VAULT_EXISTS");
    assert_eq!(refused[0]["error_type"], "AlreadyExists");
    let rejected = named(&events, "vault.open_rejected");
    assert_eq!(rejected[0]["reason"], "metadata");
    assert_eq!(rejected[0]["error_type"], "NotFound");
    assert_eq!(rejected[1]["reason"], "mode");
    assert_eq!(rejected[1]["error_code"], "VAULT_MODE");
    assert_eq!(rejected[1]["mode"], "viewer");
}

#[cfg(unix)]
fn assert_insecure_parent_logged(root: &Path, path: &Path) {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(root, std::fs::Permissions::from_mode(0o755)).unwrap();
    let (result, events) = capture(|| Vault::unlock(path, Mode::Source, phrase()).map(|_| ()));
    assert_eq!(result, Err(VaultError::Open));
    assert_clean(&events);
    assert_eq!(events.len(), 1);
    let insecure = named(&events, "vault.parent_insecure");
    assert_eq!(insecure[0]["level"], "WARN");
    assert_eq!(insecure[0]["reason"], "permissions");
}

#[test]
fn log_lock_contention_is_one_warning() {
    let _serial = TEST_LOCK.lock();
    let (_temp, path, _vault) = source_vault();
    assert_lock_contention_logged(&path);
}

#[test]
fn log_mode_mismatch_and_absent_case_are_warnings() {
    let _serial = TEST_LOCK.lock();
    let (_temp, _path, mut vault) = source_vault();
    assert_mode_mismatch_and_absent_case_logged(&mut vault);
}

#[test]
fn log_create_and_open_rejections_name_their_reason() {
    let _serial = TEST_LOCK.lock();
    let (temp, path, vault) = source_vault();
    vault.lock();
    assert_create_and_open_rejections_logged(temp.path(), &path);
}

#[cfg(unix)]
#[test]
fn log_insecure_parent_is_refused_with_its_reason() {
    let _serial = TEST_LOCK.lock();
    let (temp, path, vault) = source_vault();
    vault.lock();
    assert_insecure_parent_logged(temp.path(), &path);
}

#[test]
fn log_migration_reports_schema_versions() {
    let _serial = TEST_LOCK.lock();
    let temp = private_temp();
    let path = temp.path().join("viewer.db");
    let vault = Vault::create(&path, Mode::Viewer, phrase()).unwrap();
    vault
        .connection
        .execute_batch("DROP TABLE outbox; PRAGMA user_version=2;")
        .unwrap();
    vault.lock();
    let (mut vault, events) = capture(|| Vault::unlock(&path, Mode::Viewer, phrase()).unwrap());
    assert_clean(&events);
    let migrated = named(&events, "vault.migrate");
    assert_eq!(migrated.len(), 1);
    assert_eq!(migrated[0]["level"], "INFO");
    assert_eq!(migrated[0]["schema_from"], 2);
    assert_eq!(migrated[0]["schema_to"], 3);
    assert!(migrated[0]["duration_ms"].is_u64());
    assert_eq!(named(&events, "vault.open")[0]["version"], 2);

    // Ya al día: no hay nada que anunciar.
    let (result, events) = capture(|| vault.migrate(vault.stored_schema().unwrap()));
    assert_eq!(result, Ok(()));
    assert!(events.is_empty());

    // Migración imposible: la tabla ya existe y la transacción se revierte.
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
