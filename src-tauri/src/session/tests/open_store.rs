//! Con un almacén real abierto: la revocación que llega con el candado
//! ocupado se aplica en cuanto queda libre, y un controlador envenenado no
//! impide bloquear ni borrar.
use super::*;
use crate::test_support::scratch;

/// La revocación llega con una operación en curso y ninguna acción la sigue:
/// el vigilante la aplica en su siguiente vuelta.
#[test]
fn revocation_left_pending_is_applied_once_the_controller_is_free() {
    let (_temp, root) = scratch();
    let shared = unlocked(&root);
    let busy = shared.controller.lock().unwrap();
    assert_eq!(shared.enforce_lock(), RevokeLock::Busy);
    drop(busy);
    assert!(shared.settle_when_free());
    assert!(!store_is_open(&shared));
    assert!(!shared.revoked.load(Ordering::SeqCst));
}

/// Sin revocación pendiente el vigilante no cierra nada.
#[test]
fn settling_without_a_pending_revocation_keeps_the_store_open() {
    let (_temp, root) = scratch();
    let shared = unlocked(&root);
    assert!(!shared.settle_when_free());
    assert!(store_is_open(&shared));
}

#[test]
fn poisoned_controller_still_locks() {
    let (_temp, root) = scratch();
    let shared = unlocked(&root);
    poison(&shared);
    let view = run_action(&shared, action(r#"{"type":"lock"}"#)).unwrap();
    assert!(view.locked);
    assert!(!store_is_open(&shared));
}

#[test]
fn poisoned_controller_still_wipes() {
    let (_temp, root) = scratch();
    let shared = unlocked(&root);
    poison(&shared);
    let wipe = r#"{"type":"panic","scope":"all","confirmed":true}"#;
    let view = run_action(&shared, action(wipe)).unwrap();
    assert!(view.locked);
    assert!(view.error.is_none());
    assert!(!root.exists());
}

/// Lo demás sigue rechazado: el estado de un controlador que falló a media
/// acción no se da por bueno, pero el almacén queda cerrado.
#[test]
fn poisoned_controller_refuses_everything_else_and_closes_the_store() {
    let (_temp, root) = scratch();
    let shared = unlocked(&root);
    poison(&shared);
    let refused = run_action(&shared, action(r#"{"type":"list","page":0}"#));
    assert_eq!(refused.err(), Some(Rejection::ControllerPoisoned));
    assert!(!store_is_open(&shared));
}

/// Auditoría 6, hallazgo 6: una acción rechazada por el controlador
/// envenenado también retira la cámara.
#[test]
fn poisoned_controller_withdraws_the_camera_when_it_refuses_an_action() {
    let (_temp, root) = scratch();
    let shared = scanning(&root);
    poison(&shared);
    let refused = run_action(&shared, action(r#"{"type":"status"}"#));
    assert_eq!(refused.err(), Some(Rejection::ControllerPoisoned));
    assert!(!shared.reader_is_open());
    assert!(!store_is_open(&shared));
}

/// Y el vigilante trata el controlador envenenado como bloqueado: cierra el
/// almacén y retira la cámara sin esperar a ninguna acción.
#[test]
fn poisoned_controller_is_settled_as_locked() {
    let (_temp, root) = scratch();
    let shared = scanning(&root);
    poison(&shared);
    assert!(shared.settle_when_free());
    assert!(!shared.reader_is_open());
    assert!(!store_is_open(&shared));
}

/// Auditoría 6, hallazgo 7: una revocación que llega cuando la acción ya
/// miró la marca y aún no publicó el permiso no deja la cámara concedida.
/// La marca se mira antes de publicar: se ve, el almacén se cierra y lo que
/// se publica es que no hay cámara.
#[test]
fn revocation_racing_the_end_of_an_action_never_leaves_the_camera_granted() {
    let (_temp, root) = scratch();
    let shared = scanning(&root);
    let mut controller = shared.controller.lock().unwrap();
    let view = controller.view();
    assert!(reader_open(&view));
    // La revocación encuentra el candado ocupado por la acción en curso.
    assert_eq!(shared.enforce_lock(), RevokeLock::Busy);
    let settled = shared.settle(&mut controller, view);
    assert!(settled.locked);
    assert!(!shared.reader_is_open());
    assert!(!shared.revoked.load(Ordering::SeqCst));
    drop(controller);
}

/// Auditoría 10, B3: la revocación llega entre las dos miradas, cuando la
/// primera ya pasó y el permiso se está publicando. La segunda la ve:
/// cierra el almacén y retira el permiso recién publicado.
#[test]
fn revocation_between_the_two_looks_withdraws_the_camera_just_granted() {
    let (_temp, root) = scratch();
    let shared = scanning(&root);
    let mut controller = shared.controller.lock().unwrap();
    let view = controller.view();
    let looked = shared.apply_revocation(&mut controller, view);
    assert!(
        reader_open(&looked),
        "sin marca, la primera mirada no cambia nada"
    );
    assert_eq!(shared.enforce_lock(), RevokeLock::Busy);
    let settled = shared.publish(&mut controller, looked);
    assert!(settled.locked);
    assert!(!shared.reader_is_open());
    assert!(!shared.revoked.load(Ordering::SeqCst));
    drop(controller);
    assert!(!store_is_open(&shared));
}

/// La que llega después de la segunda mirada deja su marca y retira el
/// permiso ella misma; la aplica el siguiente que toma el controlador.
#[test]
fn revocation_after_the_last_look_stays_marked_and_withdraws_the_camera() {
    let (_temp, root) = scratch();
    let shared = scanning(&root);
    let mut controller = shared.controller.lock().unwrap();
    let view = controller.view();
    let settled = shared.settle(&mut controller, view);
    assert!(!settled.locked && shared.reader_is_open());
    assert_eq!(shared.enforce_lock(), RevokeLock::Busy);
    assert!(!shared.reader_is_open());
    assert!(shared.revoked.load(Ordering::SeqCst));
    drop(controller);
    assert!(shared.settle_when_free());
    assert!(!store_is_open(&shared));
}

/// Sin revocación, la cámara sigue a la pantalla del lector.
#[test]
fn settling_a_reader_view_without_a_revocation_grants_the_camera() {
    let (_temp, root) = scratch();
    let shared = scanning(&root);
    shared.reader_open.store(false, Ordering::SeqCst);
    assert!(!shared.settle_when_free());
    assert!(shared.reader_is_open());
}
