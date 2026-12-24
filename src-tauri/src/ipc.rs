//! Frontera con la vista web: los dos comandos que admite el núcleo, quién
//! puede llamarlos y los avisos que la interfaz recibe. Cómo se ejecuta una
//! acción y cuándo se aplica una revocación lo decide `session`; aquí solo
//! se le entrega la acción con los diálogos nativos.
mod dialogs;

use crate::{LOG_TARGET, MAIN_WINDOW, session::Shared};
use dialogs::NativeDialogs;
use sealedlines_desktop::{Action, Rejection, UiErrorKind, UiEvent, View};
use std::sync::Arc;
use tauri::Emitter;

/// Avisa a la interfaz. Un aviso perdido no detiene nada: solo se anota el tipo.
pub(crate) fn notify<R: tauri::Runtime>(target: &impl Emitter<R>, kind: &'static str) {
    if target.emit(kind, ()).is_err() {
        emit_failed(kind);
    }
}

/// Avisa a la interfaz de que la sesión se ha revocado: vacía la pantalla
/// y cierra sus diálogos sin esperar a preguntar el estado.
pub(crate) fn announce_lock<R: tauri::Runtime>(target: &impl Emitter<R>) {
    notify(target, UiEvent::PrivacyLock.name());
}

pub(crate) fn emit_failed(kind: &'static str) {
    tracing::debug!(target: LOG_TARGET, event_name = "ipc.emit_failed",
        kind,
        "No se pudo avisar a la interfaz"
    );
}

#[tauri::command]
pub(crate) async fn dispatch(
    action: Action,
    state: tauri::State<'_, Arc<Shared>>,
    window: tauri::WebviewWindow,
) -> Result<View, Rejection> {
    if !authorized(window.label(), "dispatch") {
        return Err(Rejection::UnauthorizedWindow);
    }
    let shared = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || run_action(&shared, action))
        .await
        .map_err(|_| {
            tracing::error!(target: LOG_TARGET, event_name = "ipc.task_failed",
                "La operación terminó con un fallo no controlado"
            );
            Rejection::TaskFailed
        })?
}

/// Ejecuta una acción en el núcleo con los diálogos nativos.
fn run_action(shared: &Shared, action: Action) -> Result<View, Rejection> {
    let dialogs = NativeDialogs {
        exports: shared.exports(),
    };
    shared.run(action, &dialogs)
}

/// Solo la ventana principal puede hablar con el núcleo.
fn authorized(label: &str, command: &'static str) -> bool {
    let allowed = label == MAIN_WINDOW;
    if !allowed {
        tracing::warn!(target: LOG_TARGET, event_name = "ipc.unauthorized_window",
            command,
            "Llamada rechazada desde una ventana no autorizada"
        );
    }
    allowed
}

fn log_ui_error(kind: UiErrorKind) {
    match kind {
        UiErrorKind::Render => tracing::error!(target: LOG_TARGET, event_name = "ui.error",
            kind = "render",
            "Fallo en la interfaz"
        ),
        UiErrorKind::UnhandledError => tracing::error!(target: LOG_TARGET, event_name = "ui.error",
            kind = "unhandled_error",
            "Fallo en la interfaz"
        ),
        UiErrorKind::UnhandledRejection => {
            tracing::error!(target: LOG_TARGET, event_name = "ui.error",
                kind = "unhandled_rejection",
                "Fallo en la interfaz"
            )
        }
        UiErrorKind::IpcRejected => tracing::warn!(target: LOG_TARGET, event_name = "ui.error",
            kind = "ipc_rejected",
            "La interfaz recibió un rechazo del núcleo"
        ),
    }
}

#[tauri::command]
pub(crate) fn report_ui_error(
    kind: UiErrorKind,
    window: tauri::WebviewWindow,
) -> Result<(), Rejection> {
    if !authorized(window.label(), "report_ui_error") {
        return Err(Rejection::UnauthorizedWindow);
    }
    log_ui_error(kind);
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests;
