//! El permiso de cámara sigue al lector del núcleo y se retira al revocar.
use super::*;
use crate::test_support::scratch;
use sealedlines_desktop::Refusal;

/// La acción de abrir el ejemplo ficticio, tal como llega de la interfaz.
fn demo() -> Action {
    let json = r#"{"type":"demo","label":"Ejemplo","other_label":"Otro","texts":["a","b","c"]}"#;
    serde_json::from_str(json).unwrap()
}

/// Bloqueado, el lector no se abre y la cámara no se concede.
#[test]
fn reader_does_not_open_with_the_store_locked() {
    let (_temp, root) = scratch();
    let shared = shared_over(root);
    let mut controller = shared.controller.unguarded().lock().unwrap();
    let view = controller.dispatch(Action::ScanStart {}, &NoDialogs);
    assert_eq!(
        (view.error, view.error_code),
        (Some(Refusal::UnlockFirst), Some("UI_LOCKED"))
    );
    assert!(!reader_open(&view));
    drop(controller);
}

/// Pantallas que no son el lector: sin cámara.
#[test]
fn screens_other_than_the_reader_do_not_ask_for_the_camera() {
    let (_temp, root) = scratch();
    let shared = shared_over(root);
    let mut controller = shared.controller.unguarded().lock().unwrap();
    assert!(!reader_open(
        &controller.dispatch(Action::Home {}, &NoDialogs)
    ));
    assert!(!reader_open(&controller.dispatch(demo(), &NoDialogs)));
    drop(controller);
}

/// La revocación retira el permiso aunque quedara concedido.
#[test]
fn revoke_withdraws_the_granted_camera_permission() {
    let (_temp, root) = scratch();
    let shared = scanning(&root);
    assert_eq!(shared.enforce_lock(), RevokeLock::Locked);
    assert!(!shared.reader_is_open());
}
