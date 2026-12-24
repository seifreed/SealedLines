//! El permiso de cámara sigue al lector del núcleo y se retira al revocar.
use super::super::*;
use super::{scratch_root, shared_over};

struct NoDialogs;
impl Dialogs for NoDialogs {
    fn open(
        &self,
        _: sealedlines_desktop::FileKind,
        _: &sealedlines_desktop::payload::DialogLabel,
    ) -> Option<PathBuf> {
        None
    }
    fn save(&self, _: &str) -> Option<PathBuf> {
        None
    }
}

/// La acción de abrir el ejemplo ficticio, tal como llega de la interfaz.
fn demo() -> Action {
    let json = r#"{"type":"demo","label":"Ejemplo","other_label":"Otro","texts":["a","b","c"]}"#;
    serde_json::from_str(json).unwrap()
}

/// Bloqueado, el lector no se abre y la cámara no se concede.
#[test]
fn reader_does_not_open_with_the_store_locked() {
    let root = scratch_root();
    let shared = shared_over(root.clone());
    let mut controller = shared.controller.lock().unwrap();
    let view = controller.dispatch(Action::ScanStart {}, &NoDialogs);
    assert!(view.error.is_some());
    assert!(!reader_open(&view));
    drop(controller);
    let _ = std::fs::remove_dir_all(root);
}

/// Pantallas que no son el lector: sin cámara.
#[test]
fn screens_other_than_the_reader_do_not_ask_for_the_camera() {
    let root = scratch_root();
    let shared = shared_over(root.clone());
    let mut controller = shared.controller.lock().unwrap();
    assert!(!reader_open(
        &controller.dispatch(Action::Home {}, &NoDialogs)
    ));
    assert!(!reader_open(&controller.dispatch(demo(), &NoDialogs)));
    drop(controller);
    let _ = std::fs::remove_dir_all(root);
}

/// La revocación retira el permiso aunque quedara concedido.
#[test]
fn revoke_withdraws_the_granted_camera_permission() {
    let root = scratch_root();
    let shared = shared_over(root.clone());
    shared.reader_open.store(true, Ordering::SeqCst);
    shared.enforce_lock();
    assert!(!shared.reader_open.load(Ordering::SeqCst));
    let _ = std::fs::remove_dir_all(root);
}
