//! Pruebas del adaptador IPC, por tema. Aquí vive solo el apoyo que
//! comparten entre sí y con las del vigilante.
use super::{
    revoke::{RevokeLock, lock_on_revoke, log_revoke},
    shared::{log_controller_poisoned, reader_open},
    *,
};
use sealedlines_desktop::{Adapters, Screen, WatchFlag};
use sealedlines_qr::QrCodes;
use sealedlines_store::{DiskFiles, SystemClock, SystemEntropy, VaultGate};
use std::{
    path::{Path, PathBuf},
    sync::{Mutex, atomic::AtomicBool},
    time::{Duration, Instant},
};

mod asking;
mod dialogs;
mod first_half;
mod log;
mod open_store;
mod reader;
mod revoke;
mod ui_error;

/// Frase sintética del almacén de estas pruebas.
const PHRASE: &str = "frase sintética de pruebas ipc";

/// Estado compartido recién arrancado: bloqueado, con la vigilancia lista y sin lector.
fn shared_over(root: PathBuf) -> Shared {
    let shared = Shared::new(root, None);
    shared.set_monitor_ready(true);
    shared
}

/// Una acción tal como llega de la interfaz.
fn action(json: &str) -> Action {
    serde_json::from_str(json).unwrap()
}

/// Crea y abre el almacén de la fuente con las acciones de la interfaz.
fn unlock(shared: &Shared) {
    run_action(shared, action(r#"{"type":"select_mode","mode":"source"}"#)).unwrap();
    let unlock = format!(r#"{{"type":"unlock","phrase":"{PHRASE}","confirmation":"{PHRASE}"}}"#);
    assert!(!run_action(shared, action(&unlock)).unwrap().locked);
}

/// Estado compartido con el almacén de la fuente recién creado y abierto.
pub(crate) fn unlocked(root: &Path) -> Arc<Shared> {
    let shared = Arc::new(shared_over(root.to_owned()));
    unlock(&shared);
    shared
}

/// El almacén sigue abierto dentro del controlador, envenenado o no.
pub(crate) fn store_is_open(shared: &Shared) -> bool {
    let mut controller = shared.controller.lock().unwrap_or_else(|e| e.into_inner());
    !controller.view().locked
}

/// Almacén abierto con el lector de códigos en pantalla y la cámara concedida.
fn scanning(root: &Path) -> Arc<Shared> {
    let shared = unlocked(root);
    let view = run_action(&shared, action(r#"{"type":"scan_start"}"#)).unwrap();
    assert!(reader_open(&view));
    assert!(shared.reader_is_open());
    shared
}
