//! Con un almacén real abierto: la revocación que llega con el candado
//! ocupado se aplica en cuanto queda libre, y un controlador envenenado no
//! impide bloquear ni borrar.
use super::super::*;
use super::{scratch_root, shared_over};

/// Frase sintética del almacén de estas pruebas.
const PHRASE: &str = "frase sintética de pruebas ipc";

/// Una acción tal como llega de la interfaz.
fn action(json: &str) -> Action {
    serde_json::from_str(json).unwrap()
}

/// Estado compartido con el almacén de la fuente recién creado y abierto.
fn unlocked(root: &Path) -> Arc<Shared> {
    let shared = Arc::new(shared_over(root.to_owned()));
    run_action(&shared, action(r#"{"type":"select_mode","mode":"source"}"#)).unwrap();
    let unlock = format!(r#"{{"type":"unlock","phrase":"{PHRASE}","confirmation":"{PHRASE}"}}"#);
    let view = run_action(&shared, action(&unlock)).unwrap();
    assert!(!view.locked);
    shared
}

/// Deja envenenado el candado del controlador, como un fallo a media acción.
fn poison(shared: &Arc<Shared>) {
    let poisoner = shared.clone();
    let _ = std::thread::spawn(move || {
        let _guard = poisoner.controller.lock().unwrap();
        // Sin mensaje: el fallo solo sirve para envenenar el candado.
        std::panic::resume_unwind(Box::new(()));
    })
    .join();
    assert!(shared.controller.is_poisoned());
}

/// El almacén sigue abierto dentro del controlador, envenenado o no.
fn store_is_open(shared: &Shared) -> bool {
    let mut controller = shared.controller.lock().unwrap_or_else(|e| e.into_inner());
    !controller.view().locked
}

/// La revocación llega con una operación en curso y ninguna acción la sigue:
/// el vigilante la aplica en su siguiente vuelta.
#[test]
fn revocation_left_pending_is_applied_once_the_controller_is_free() {
    let root = scratch_root();
    let shared = unlocked(&root);
    let busy = shared.controller.lock().unwrap();
    assert_eq!(shared.enforce_lock(), RevokeLock::Busy);
    drop(busy);
    assert!(shared.settle_when_free());
    assert!(!store_is_open(&shared));
    assert!(!shared.revoked.load(Ordering::SeqCst));
    let _ = std::fs::remove_dir_all(root);
}

/// Sin revocación pendiente el vigilante no cierra nada.
#[test]
fn settling_without_a_pending_revocation_keeps_the_store_open() {
    let root = scratch_root();
    let shared = unlocked(&root);
    assert!(!shared.settle_when_free());
    assert!(store_is_open(&shared));
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn poisoned_controller_still_locks() {
    let root = scratch_root();
    let shared = unlocked(&root);
    poison(&shared);
    let view = run_action(&shared, action(r#"{"type":"lock"}"#)).unwrap();
    assert!(view.locked);
    assert!(!store_is_open(&shared));
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn poisoned_controller_still_wipes() {
    let root = scratch_root();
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
    let root = scratch_root();
    let shared = unlocked(&root);
    poison(&shared);
    let refused = run_action(&shared, action(r#"{"type":"list","page":0}"#));
    assert_eq!(refused.err(), Some(Rejection::ControllerPoisoned));
    assert!(!store_is_open(&shared));
    let _ = std::fs::remove_dir_all(root);
}

/// Almacén abierto con el lector de códigos en pantalla y la cámara concedida.
fn scanning(root: &Path) -> Arc<Shared> {
    let shared = unlocked(root);
    let view = run_action(&shared, action(r#"{"type":"scan_start"}"#)).unwrap();
    assert!(reader_open(&view));
    assert!(shared.reader_is_open());
    shared
}

/// Auditoría 6, hallazgo 6: una acción rechazada por el controlador
/// envenenado también retira la cámara.
#[test]
fn poisoned_controller_withdraws_the_camera_when_it_refuses_an_action() {
    let root = scratch_root();
    let shared = scanning(&root);
    poison(&shared);
    let refused = run_action(&shared, action(r#"{"type":"status"}"#));
    assert_eq!(refused.err(), Some(Rejection::ControllerPoisoned));
    assert!(!shared.reader_is_open());
    assert!(!store_is_open(&shared));
    let _ = std::fs::remove_dir_all(root);
}

/// Y el vigilante trata el controlador envenenado como bloqueado: cierra el
/// almacén y retira la cámara sin esperar a ninguna acción.
#[test]
fn poisoned_controller_is_settled_as_locked() {
    let root = scratch_root();
    let shared = scanning(&root);
    poison(&shared);
    assert!(shared.settle_when_free());
    assert!(!shared.reader_is_open());
    assert!(!store_is_open(&shared));
    let _ = std::fs::remove_dir_all(root);
}

/// Auditoría 6, hallazgo 7: una revocación que llega cuando la acción ya
/// miró la marca y aún no publicó el permiso no deja la cámara concedida.
/// Publicar va antes de mirar: la marca se ve y el almacén se cierra.
#[test]
fn revocation_racing_the_end_of_an_action_never_leaves_the_camera_granted() {
    let root = scratch_root();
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
    let _ = std::fs::remove_dir_all(root);
}

/// Sin revocación, la cámara sigue a la pantalla del lector.
#[test]
fn settling_a_reader_view_without_a_revocation_grants_the_camera() {
    let root = scratch_root();
    let shared = scanning(&root);
    shared.reader_open.store(false, Ordering::SeqCst);
    assert!(!shared.settle_when_free());
    assert!(shared.reader_is_open());
    let _ = std::fs::remove_dir_all(root);
}
