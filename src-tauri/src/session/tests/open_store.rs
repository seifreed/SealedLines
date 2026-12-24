//! Con un almacén real abierto: el vigilante no cierra lo que nadie ha
//! revocado, y un controlador envenenado no impide bloquear ni borrar.
use super::*;
use crate::test_support::scratch;

/// Sin revocación el vigilante no cierra nada.
#[test]
fn settling_without_a_revocation_keeps_the_store_open() {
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

/// Sin revocación, la cámara sigue a la pantalla del lector.
#[test]
fn settling_a_reader_view_without_a_revocation_grants_the_camera() {
    let (_temp, root) = scratch();
    let shared = scanning(&root);
    shared.gate().withdraw_camera();
    assert!(!shared.settle_when_free());
    assert!(shared.reader_is_open());
}
