//! Pruebas del adaptador IPC, por tema. Aquí vive solo el apoyo que comparten.
use super::*;

mod asking;
mod dialogs;
mod log;
mod open_store;
mod reader;
mod revoke;
mod ui_error;

/// Estado compartido recién arrancado: bloqueado, con la vigilancia lista y sin lector.
fn shared_over(root: PathBuf) -> Shared {
    let shared = Shared::new(root, None);
    shared.set_monitor_ready(true);
    shared
}
