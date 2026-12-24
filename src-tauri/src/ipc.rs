//! Frontera con la vista web: los dos comandos que admite el núcleo, quién
//! puede llamarlos y cómo se ejecuta una acción. El estado que comparten con
//! la vigilancia de sesión, y cuándo se aplica una revocación, está en
//! `shared`; por qué se revoca y qué queda anotado, en `revoke`.
//!
//! El candado del controlador nunca se retiene mientras la persona contesta
//! a un diálogo nativo: la acción se parte en dos (`begin` y `resume`) y el
//! candado se suelta entre ambas. Así revocar la sesión con un diálogo
//! abierto cierra el almacén en el acto, y el candado solo puede encontrarse
//! ocupado lo que dura una acción sin nadie esperando (decisión 0037). La
//! revocación que lo encuentra ocupado la aplica esa acción antes de
//! soltarlo, vaya a terminar o a preguntar (decisión 0041).
mod dialogs;
mod revoke;
mod shared;

use dialogs::NativeDialogs;
pub(crate) use revoke::reason;
use sealedlines_desktop::{Action, Controller, Dialogs, Rejection, Step, UiErrorKind, View};
pub(crate) use shared::Shared;
use std::sync::{Arc, MutexGuard, PoisonError, atomic::Ordering};
use tauri::Emitter;

use crate::LOG_TARGET;

/// Única ventana que puede hablar con el núcleo y recibir la cámara.
pub(crate) const MAIN_WINDOW: &str = "main";

/// Avisa a la interfaz. Un aviso perdido no detiene nada: solo se anota el tipo.
pub(crate) fn notify<R: tauri::Runtime>(target: &impl Emitter<R>, kind: &'static str) {
    if target.emit(kind, ()).is_err() {
        emit_failed(kind);
    }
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

/// El controlador para ejecutar una acción. Un candado envenenado por un
/// fallo anterior cierra antes que nada el almacén que quedara abierto, y
/// solo deja pasar las acciones que protegen (`protective`): bloquear,
/// volver al inicio y el borrado de pánico no pueden depender de que lo
/// anterior terminara bien. El resto se rechaza, porque el estado de una
/// acción que falló a medias no se da por bueno.
fn controller_for(
    shared: &Shared,
    protective: bool,
) -> Result<MutexGuard<'_, Controller>, Rejection> {
    match shared.controller.lock() {
        Ok(controller) => Ok(controller),
        Err(poisoned) => {
            let mut controller = poisoned.into_inner();
            // También retira la cámara: una acción rechazada aquí no llega
            // a publicar el permiso que corresponde a su vista.
            shared.close_poisoned(&mut controller);
            if protective {
                Ok(controller)
            } else {
                Err(Rejection::ControllerPoisoned)
            }
        }
    }
}

/// El controlador con la revocación pendiente ya aplicada.
fn settled_controller(
    shared: &Shared,
    protective: bool,
) -> Result<MutexGuard<'_, Controller>, Rejection> {
    let mut controller = controller_for(shared, protective)?;
    if shared.revoked.swap(false, Ordering::SeqCst) {
        controller.lock();
    }
    Ok(controller)
}

/// Ejecuta una acción en el núcleo con los diálogos nativos.
fn run_action(shared: &Shared, action: Action) -> Result<View, Rejection> {
    let dialogs = NativeDialogs {
        exports: shared.exports.as_deref(),
    };
    run_with(shared, action, &dialogs)
}

/// Ejecuta una acción en el núcleo, preguntando con `dialogs` si hace falta.
/// Una revocación pendiente se aplica antes y después de cada mitad, también
/// cuando la primera termina en una pregunta: el diálogo no se abre sobre un
/// almacén ya revocado, la vista que vuelve nunca lo muestra y la cámara
/// sigue a la pantalla que decide el núcleo, no a la interfaz.
///
/// El candado del controlador se toma dos veces y se suelta mientras la
/// persona contesta: en ese rato revocar, bloquear y borrar encuentran el
/// controlador libre. Las demás acciones esperan su turno, como cuando el
/// candado duraba toda la acción, y el núcleo descarta la respuesta si la
/// sesión ya no es la que hizo la pregunta.
fn run_with(shared: &Shared, action: Action, dialogs: &dyn Dialogs) -> Result<View, Rejection> {
    let protective = action.is_protective();
    // El turno no protege ningún dato, solo el orden: envenenado sirve igual.
    let _turn = (!protective).then(|| shared.turn.lock().unwrap_or_else(PoisonError::into_inner));
    let asking = {
        let mut controller = settled_controller(shared, protective)?;
        let begun = controller.begin(action);
        match shared.settle_step(&mut controller, begun) {
            Step::Done(view) => return Ok(*view),
            Step::Ask(asking) => asking,
        }
    };
    let chosen = shared.ask(&asking, dialogs);
    let mut controller = settled_controller(shared, false)?;
    let view = controller.resume(asking, chosen);
    Ok(shared.settle(&mut controller, view))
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
