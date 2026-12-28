use super::UiEvent;
use crate::LOG_TARGET;
use crate::ipc::{announce_lock, notify};
use crate::session::{Shared, reason};
use std::sync::Arc;
use tauri::Manager;

/// Lo que un cambio de la ventana pide hacer.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum WindowChange {
    /// Perdió el foco: la interfaz tapa lo que enseña.
    Covered,
    /// Recuperó el foco.
    Focused,
    /// Se cierra o se destruyó: la sesión se revoca.
    Closed,
}

/// Qué pide un evento de la ventana, si pide algo. Cerrarla revoca la
/// sesión dos veces, al pedirse el cierre y al destruirse; la segunda no
/// encuentra nada abierto.
pub(super) fn window_change(event: &tauri::WindowEvent) -> Option<WindowChange> {
    match event {
        tauri::WindowEvent::Focused(false) => Some(WindowChange::Covered),
        tauri::WindowEvent::Focused(true) => Some(WindowChange::Focused),
        tauri::WindowEvent::Destroyed | tauri::WindowEvent::CloseRequested { .. } => {
            Some(WindowChange::Closed)
        }
        _ => None,
    }
}

pub(super) fn on_window_event(window: &tauri::Window, event: &tauri::WindowEvent) {
    match window_change(event) {
        Some(WindowChange::Covered) => {
            tracing::trace!(target: LOG_TARGET, event_name = "window.focus_changed",
                state = "blurred",
                "Ventana sin foco"
            );
            notify(window, UiEvent::PrivacyCover.name());
        }
        Some(WindowChange::Focused) => {
            tracing::trace!(target: LOG_TARGET, event_name = "window.focus_changed",
                state = "focused",
                "Ventana con foco"
            );
            notify(window, UiEvent::PrivacyFocus.name());
        }
        Some(WindowChange::Closed) => {
            window
                .state::<Arc<Shared>>()
                .revoke(reason::WINDOW_CLOSED, || announce_lock(window.app_handle()));
        }
        None => {}
    }
}
