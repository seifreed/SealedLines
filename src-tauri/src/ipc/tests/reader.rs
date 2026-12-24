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

/// Bloqueado, el lector no se abre y la cámara no se concede.
#[test]
fn el_lector_no_se_abre_con_el_almacen_bloqueado() {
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
fn las_pantallas_que_no_son_el_lector_no_piden_camara() {
    let root = scratch_root();
    let shared = shared_over(root.clone());
    let mut controller = shared.controller.lock().unwrap();
    assert!(!reader_open(
        &controller.dispatch(Action::Home {}, &NoDialogs)
    ));
    assert!(!reader_open(
        &controller.dispatch(Action::Demo {}, &NoDialogs)
    ));
    drop(controller);
    let _ = std::fs::remove_dir_all(root);
}

/// La revocación retira el permiso aunque quedara concedido.
#[test]
fn revocar_retira_el_permiso_de_camara_concedido() {
    let root = scratch_root();
    let shared = shared_over(root.clone());
    shared.reader_open.store(true, Ordering::SeqCst);
    shared.enforce_lock();
    assert!(!shared.reader_open.load(Ordering::SeqCst));
    let _ = std::fs::remove_dir_all(root);
}
