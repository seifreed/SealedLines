//! Registro de crear, abrir y cerrar un almacén.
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

/// Eventos de crear un almacén, cerrarlo, abrirlo y cerrarlo otra vez.
fn created_and_reopened_events() -> Vec<Value> {
    let temp = private_temp();
    let path = temp.path().join("source.db");
    let ((), events) = capture(|| {
        SourceVault::create(&path, phrase()).unwrap().lock();
        SourceVault::unlock(&path, phrase()).unwrap().lock();
    });
    events
}

#[test]
fn log_create_and_reopen_raise_no_warning_or_error() {
    let _serial = TEST_LOCK.lock();
    let events = created_and_reopened_events();
    assert_clean(&events);
    assert_eq!(at_level(&events, "WARN") + at_level(&events, "ERROR"), 0);
}

#[test]
fn log_create_is_one_info_event_with_mode_schema_and_duration() {
    let _serial = TEST_LOCK.lock();
    let events = created_and_reopened_events();
    let created = named(&events, "vault.create");
    assert_eq!(created.len(), 1);
    assert_eq!(created[0]["level"], "INFO");
    assert_eq!(created[0]["mode"], "source");
    assert_eq!(created[0]["schema_to"], 3);
    assert!(created[0]["duration_ms"].is_u64());
}

/// Un almacén nuevo se construye desde el esquema 1.
#[test]
fn log_new_store_reports_one_migration_from_schema_one() {
    let _serial = TEST_LOCK.lock();
    let events = created_and_reopened_events();
    let migrated = named(&events, "vault.migrate");
    assert_eq!(migrated.len(), 1);
    assert_eq!(migrated[0]["schema_from"], 1);
}

#[test]
fn log_open_is_one_info_event_with_mode_version_and_duration() {
    let _serial = TEST_LOCK.lock();
    let events = created_and_reopened_events();
    let opened = named(&events, "vault.open");
    assert_eq!(opened.len(), 1);
    assert_eq!(opened[0]["level"], "INFO");
    assert_eq!(opened[0]["mode"], "source");
    assert_eq!(opened[0]["version"], 3);
    assert!(opened[0]["duration_ms"].is_u64());
}

#[test]
fn log_close_is_one_info_event_per_store_carrying_only_its_mode() {
    let _serial = TEST_LOCK.lock();
    let events = created_and_reopened_events();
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
}

#[test]
fn log_create_close_open_and_close_come_in_that_order() {
    let _serial = TEST_LOCK.lock();
    let events = created_and_reopened_events();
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
    SourceVault::create(&path, phrase()).unwrap().lock();
    let (result, events) = capture(|| {
        SourceVault::unlock(&path, phrase_of("otra frase sintética incorrecta")).map(|_| ())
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

#[test]
fn log_lock_contention_is_one_warning() {
    let _serial = TEST_LOCK.lock();
    let (_temp, path, _vault) = source_vault();
    let path = path.as_path();
    let (result, events) = capture(|| SourceVault::unlock(path, phrase()).map(|_| ()));
    assert_eq!(result, Err(VaultError::Locked));
    assert_clean(&events);
    assert_eq!(events.len(), 1);
    let contention = named(&events, "vault.lock_contention");
    assert_eq!(contention[0]["level"], "WARN");
    assert_eq!(contention[0]["reason"], "held");
    assert_eq!(contention[0]["error_code"], "VAULT_LOCKED");
    assert_eq!(contention[0]["error_type"], "WouldBlock");
}

#[cfg(unix)]
#[test]
fn log_insecure_parent_is_refused_with_its_reason() {
    use std::os::unix::fs::PermissionsExt;
    let _serial = TEST_LOCK.lock();
    let (temp, path, vault) = source_vault();
    vault.lock();
    let (root, path) = (temp.path(), path.as_path());
    std::fs::set_permissions(root, std::fs::Permissions::from_mode(0o755)).unwrap();
    let (result, events) = capture(|| SourceVault::unlock(path, phrase()).map(|_| ()));
    assert_eq!(result, Err(VaultError::Open));
    assert_clean(&events);
    assert_eq!(events.len(), 1);
    let insecure = named(&events, "vault.parent_insecure");
    assert_eq!(insecure[0]["level"], "WARN");
    assert_eq!(insecure[0]["reason"], "permissions");
}

/// Lo que se presenta como una frase que no abre deja la misma constancia,
/// campo por campo, que una frase que de verdad no abre.
#[test]
fn log_refusal_presented_as_a_wrong_phrase_is_the_event_of_a_real_one() {
    let _serial = TEST_LOCK.lock();
    let temp = private_temp();
    let path = temp.path().join("source.db");
    SourceVault::create(&path, phrase()).unwrap().lock();
    let (real, real_events) = capture(|| {
        SourceVault::unlock(&path, phrase_of("otra frase sintética incorrecta")).map(|_| ())
    });
    let (presented, events) = capture(|| refuse_as_wrong_phrase(Mode::Source));
    assert_eq!(real, Err(presented));
    assert_eq!((real_events.len(), events.len()), (1, 1));
    for field in ["event_name", "level", "mode", "error_code", "error_type"] {
        assert_eq!(events[0][field], real_events[0][field], "{field}");
    }
    assert_eq!(events[0]["error_type"], "NotADatabase");
}
