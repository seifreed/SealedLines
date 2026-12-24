//! Pruebas del adaptador IPC, por tema. Aquí vive solo el apoyo que comparten.
use super::*;

mod dialogs;
mod log;
mod open_store;
mod reader;
mod revoke;
mod ui_error;

/// Carpeta de almacenes que ninguna otra prueba usa. Nada la crea hasta que
/// un controlador escribe en ella.
fn scratch_root() -> PathBuf {
    std::env::temp_dir().join(format!(
        "sealedlines-prueba-{}",
        sealedlines_diagnostics::testing::new_correlation_id()
    ))
}

/// Estado compartido recién arrancado: bloqueado, con la vigilancia lista y sin lector.
fn shared_over(root: PathBuf) -> Shared {
    let watch = WatchFlag::default();
    watch.set(true);
    Shared {
        controller: Mutex::new(controller(root, watch.clone())),
        revoked: AtomicBool::new(false),
        watch,
        poison_logged: AtomicBool::new(false),
        reader_open: AtomicBool::new(false),
        exports: None,
    }
}

/// Los eventos tal como se depuran, para buscar en ellos lo que no debe salir.
fn serde_json_text<T: std::fmt::Debug>(events: &[T]) -> String {
    format!("{events:?}")
}
