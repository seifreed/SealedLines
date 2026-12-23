//! Registro del borrado y silencio de todo lo que toca la frase de coacción.
use super::*;
use sealedlines_diagnostics::testing::capture;

#[test]
fn log_duress_configuration_attempts_and_clearing_are_silent() {
    let _serial = TEST_LOCK.lock();
    let temp = private_temp();
    let (store, _) = populated(temp.path());
    let ((), events) = capture(|| {
        ensure_guard(&store);
        configure(&store, &secret(REAL), &secret(DURESS), &secret(DURESS)).unwrap();
        assert!(configure(&store, &secret(WRONG), &secret(DURESS), &secret(DURESS)).is_err());
        clear(&store).unwrap();
    });
    assert!(events.is_empty(), "{events:?}");
}

#[test]
fn log_wipe_refused_by_another_session_is_one_lock_contention() {
    let _serial = TEST_LOCK.lock();
    let temp = private_temp();
    let (store, _) = populated(temp.path());
    let open = Vault::unlock(&store, Mode::Source, phrase(REAL)).unwrap();
    let (result, events) = capture(|| destroy_store(&store));
    assert_eq!(result, Err(VaultError::Locked));
    assert_eq!(events.len(), 1);
    assert_eq!(events[0]["event_name"], "vault.lock_contention");
    open.lock();
}

#[cfg(unix)]
#[test]
fn log_wipe_residue_is_one_warning_per_file_with_step_and_kind() {
    let _serial = TEST_LOCK.lock();
    if skipped_as_root() {
        return;
    }
    let temp = private_temp();
    let (store, _) = populated(temp.path());
    let (result, events) = capture(|| destroy_in_read_only_folder(&store));
    assert_eq!(result, Err(VaultError::WipeResidue));
    let failed = sealedlines_diagnostics::testing::named(&events, "vault.wipe_failed");
    assert_eq!(failed.len(), 3);
    for event in failed {
        assert_eq!(event["level"], "WARN");
        assert_eq!(event["step"], "remove");
        assert_eq!(event["error_type"], "PermissionDenied");
        assert_eq!(event["error_code"], "VAULT_WIPE");
    }
    let all = serde_json::to_string(&events).unwrap();
    assert!(!all.contains("[redacted]") && !all.contains("source.db"));
}

#[cfg(unix)]
#[test]
fn log_wipe_that_clears_an_earlier_residue_is_silent() {
    let _serial = TEST_LOCK.lock();
    if skipped_as_root() {
        return;
    }
    let temp = private_temp();
    let (store, _) = populated(temp.path());
    destroy_in_read_only_folder(&store).unwrap_err();
    let (result, events) = capture(|| destroy_store(&store));
    assert_eq!(result, Ok(()));
    assert!(events.is_empty(), "{events:?}");
}

#[test]
fn log_clean_wipe_is_silent() {
    let _serial = TEST_LOCK.lock();
    let temp = private_temp();
    let (store, _) = populated(temp.path());
    let (result, events) = capture(|| destroy_store(&store));
    assert_eq!(result, Ok(()));
    assert!(events.is_empty(), "{events:?}");
}
