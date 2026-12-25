//! Revocación de la sesión: cierra el almacén con el candado libre, ocupado o envenenado.
use super::*;
use crate::test_support::scratch;
use sealedlines_diagnostics::testing::{capture, named};

/// Con el controlador libre, la revocación de producción cierra el almacén
/// en el acto y deja solo su constancia.
#[test]
fn revoke_locks_with_the_mutex_free() {
    let (_temp, root) = scratch();
    let shared = unlocked(&root);
    let (outcome, events) = capture(|| shared.revoke_unannounced(reason::SUSPEND));
    assert_eq!(outcome, RevokeLock::Locked);
    assert!(!store_is_open(&shared));
    let revoked = named(&events, "session.revoked");
    assert_eq!(revoked.len(), 1);
    assert_eq!(revoked[0]["reason"], "suspend");
    for absent in [
        "session.revoke_after_poison",
        "session.revoke_pending",
        "ipc.controller_poisoned",
    ] {
        assert!(named(&events, absent).is_empty(), "{absent}");
    }
}

/// Con el candado envenenado cierra igualmente, y lo dice: la revocación lo
/// toma como cualquier otro dueño, así que es ella quien deja constancia
/// del fallo anterior si nadie lo había encontrado antes.
#[test]
fn revoke_locks_even_with_a_poisoned_mutex() {
    let (_temp, root) = scratch();
    let shared = unlocked(&root);
    poison(&shared);
    let (outcome, events) = capture(|| shared.revoke_unannounced(reason::WINDOW_CLOSED));
    assert_eq!(outcome, RevokeLock::Recovered);
    assert!(!store_is_open(&shared));
    // El candado sigue envenenado: `dispatch` continúa pidiendo reiniciar.
    assert!(shared.controller.unguarded().is_poisoned());
    assert_eq!(named(&events, "session.revoked").len(), 1);
    let recovered = named(&events, "session.revoke_after_poison");
    assert_eq!(recovered.len(), 1);
    assert_eq!(recovered[0]["level"], "ERROR");
    assert_eq!(recovered[0]["reason"], "window_closed");
    let poisoned = named(&events, "ipc.controller_poisoned");
    assert_eq!(poisoned.len(), 1, "lo anota quien lo encuentra");
    assert_eq!(poisoned[0]["level"], "ERROR");
    assert!(named(&events, "session.revoke_pending").is_empty());
}

/// Un bloqueo de pantalla no espera a nadie: con una acción a medias la
/// revocación de producción responde `Busy` sin ponerse a esperarla, y deja
/// dicho que el almacén se cerrará cuando termine. Lo cierra la acción.
#[test]
fn revoke_does_not_wait_for_an_operation_in_progress() {
    let (_temp, root) = scratch();
    let shared = unlocked(&root);
    let paused = pausing(&shared, false);
    std::thread::scope(|scope| {
        let acting = scope.spawn(|| run_action(&shared, action(r#"{"type":"status"}"#)));
        paused.started.recv_timeout(SOON).unwrap();
        let (outcome, events) = capture(|| shared.revoke_unannounced(reason::SESSION_LOCK));
        assert_eq!(outcome, RevokeLock::Busy);
        assert_eq!(paused.waits.load(Ordering::SeqCst), 0, "sin esperar");
        assert_eq!(named(&events, "session.revoked").len(), 1);
        let pending = named(&events, "session.revoke_pending");
        assert_eq!(pending.len(), 1);
        assert_eq!(pending[0]["reason"], "session_lock");
        assert!(named(&events, "session.revoke_after_poison").is_empty());
        paused.resume.send(()).unwrap();
        assert!(acting.join().unwrap().unwrap().locked);
    });
    assert!(!store_is_open(&shared));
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
