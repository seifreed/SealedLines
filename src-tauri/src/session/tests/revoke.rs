//! Revocación de la sesión: cierra el almacén con el candado libre, ocupado o envenenado.
use super::*;
use crate::test_support::scratch;
use sealedlines_diagnostics::testing::{capture, named};

#[test]
fn revoke_locks_with_the_mutex_free() {
    let vault = Mutex::new(true);
    let (outcome, events) = capture(|| {
        let outcome = lock_on_revoke(&vault, |mut open| *open = false);
        log_revoke(reason::SUSPEND, outcome);
        outcome
    });
    assert_eq!(outcome, RevokeLock::Locked);
    assert!(!*vault.lock().unwrap());
    assert_eq!(named(&events, "session.revoked")[0]["reason"], "suspend");
    assert!(named(&events, "session.revoke_after_poison").is_empty());
}

#[test]
fn revoke_locks_even_with_a_poisoned_mutex() {
    let vault = Arc::new(Mutex::new(true));
    poison_mutex(&vault, |vault| vault);
    let (outcome, events) = capture(|| {
        let outcome = lock_on_revoke(&vault, |mut open| *open = false);
        log_revoke(reason::WINDOW_CLOSED, outcome);
        outcome
    });
    assert_eq!(outcome, RevokeLock::Recovered);
    assert!(!*vault.lock().unwrap_or_else(|e| e.into_inner()));
    // El candado sigue envenenado: `dispatch` continúa pidiendo reiniciar.
    assert!(vault.is_poisoned());
    assert_eq!(named(&events, "session.revoked").len(), 1);
    let recovered = named(&events, "session.revoke_after_poison");
    assert_eq!(recovered.len(), 1);
    assert_eq!(recovered[0]["level"], "ERROR");
    assert_eq!(recovered[0]["reason"], "window_closed");
}

#[test]
fn revoke_does_not_wait_for_an_operation_in_progress() {
    let vault = Mutex::new(true);
    let held = vault.lock().unwrap();
    let (outcome, events) = capture(|| {
        let outcome = lock_on_revoke(&vault, |mut open| *open = false);
        log_revoke(reason::SESSION_LOCK, outcome);
        outcome
    });
    assert_eq!(outcome, RevokeLock::Busy);
    assert!(*held);
    assert_eq!(named(&events, "session.revoked").len(), 1);
    assert!(named(&events, "session.revoke_after_poison").is_empty());
}

#[test]
fn revoke_locks_a_real_poisoned_controller() {
    let (_temp, root) = scratch();
    let shared = scanning(&root);
    poison(&shared);
    assert_eq!(shared.enforce_lock(), RevokeLock::Recovered);
    assert!(!store_is_open(&shared));
    assert!(!shared.reader_is_open());
}

/// Revocar avisando: cuando la interfaz recibe el aviso, el almacén ya está
/// cerrado y la revocación consta con su motivo.
#[test]
fn revoke_closes_the_store_and_then_announces() {
    let (_temp, root) = scratch();
    let shared = unlocked(&root);
    let mut open_when_announced = None;
    let ((), events) = capture(|| {
        shared.revoke(reason::WINDOW_CLOSED, || {
            open_when_announced = Some(store_is_open(&shared));
        });
    });
    assert_eq!(open_when_announced, Some(false));
    let revoked = named(&events, "session.revoked");
    assert_eq!(revoked.len(), 1);
    assert_eq!(revoked[0]["reason"], "window_closed");
}

#[test]
fn poisoned_controller_is_noted_once_per_process() {
    let (_temp, root) = scratch();
    let shared = shared_over(root);
    // El sondeo de la interfaz repite la llamada cada segundo.
    let ((), events) = capture(|| {
        for _ in 0..120 {
            log_controller_poisoned(&shared.poison_logged);
        }
    });
    assert_eq!(events.len(), 1);
    assert_eq!(events[0]["event_name"], "ipc.controller_poisoned");
    assert_eq!(events[0]["level"], "ERROR");
}

/// Otro proceso (otro estado compartido) vuelve a anotarlo.
#[test]
fn poisoned_controller_is_noted_again_in_another_shared_state() {
    let ((), events) = capture(|| log_controller_poisoned(&AtomicBool::new(false)));
    assert_eq!(named(&events, "ipc.controller_poisoned").len(), 1);
}
