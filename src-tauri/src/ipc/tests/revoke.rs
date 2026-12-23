//! Revocación de la sesión: cierra el almacén con el candado libre, ocupado o envenenado.
use super::super::*;
use super::{scratch_root, shared_over};
use sealedlines_diagnostics::testing::{capture, named};

#[test]
fn revocar_cierra_con_el_candado_libre() {
    let vault = Mutex::new(true);
    let (outcome, events) = capture(|| {
        let outcome = lock_on_revoke(&vault, |open| *open = false);
        log_revoke(reason::SUSPEND, outcome);
        outcome
    });
    assert_eq!(outcome, RevokeLock::Locked);
    assert!(!*vault.lock().unwrap());
    assert_eq!(named(&events, "session.revoked")[0]["reason"], "suspend");
    assert!(named(&events, "session.revoke_after_poison").is_empty());
}

#[test]
fn revocar_cierra_aunque_el_candado_este_envenenado() {
    let vault = Arc::new(Mutex::new(true));
    let poisoner = vault.clone();
    let _ = std::thread::spawn(move || {
        let _guard = poisoner.lock().unwrap();
        // Sin mensaje: el fallo solo sirve para envenenar el candado.
        std::panic::resume_unwind(Box::new(()));
    })
    .join();
    assert!(vault.is_poisoned());
    let (outcome, events) = capture(|| {
        let outcome = lock_on_revoke(&vault, |open| *open = false);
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
fn revocar_no_espera_a_una_operacion_en_curso() {
    let vault = Mutex::new(true);
    let held = vault.lock().unwrap();
    let (outcome, events) = capture(|| {
        let outcome = lock_on_revoke(&vault, |open| *open = false);
        log_revoke(reason::SESSION_LOCK, outcome);
        outcome
    });
    assert_eq!(outcome, RevokeLock::Busy);
    assert!(*held);
    assert_eq!(named(&events, "session.revoked").len(), 1);
    assert!(named(&events, "session.revoke_after_poison").is_empty());
}

#[test]
fn revocar_cierra_un_controlador_real_envenenado() {
    let shared = Arc::new(shared_over(scratch_root()));
    let poisoner = shared.clone();
    let _ = std::thread::spawn(move || {
        let _guard = poisoner.controller.lock().unwrap();
        std::panic::resume_unwind(Box::new(()));
    })
    .join();
    assert_eq!(shared.enforce_lock(), RevokeLock::Recovered);
    assert!(shared.revoked.load(Ordering::SeqCst));
    let mut controller = shared.controller.lock().unwrap_or_else(|e| e.into_inner());
    assert!(controller.view().locked);
}

#[test]
fn el_controlador_envenenado_se_anota_una_sola_vez_por_proceso() {
    let shared = shared_over(scratch_root());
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
fn el_controlador_envenenado_se_anota_de_nuevo_en_otro_estado_compartido() {
    let ((), events) = capture(|| log_controller_poisoned(&AtomicBool::new(false)));
    assert_eq!(named(&events, "ipc.controller_poisoned").len(), 1);
}
