//! Cámara de la vista web: solo se concede mientras el núcleo tiene abierto el
//! lector de códigos. Cualquier otro permiso de la vista web se deniega.
use crate::ipc::MAIN_WINDOW;
use tauri::webview::{PermissionKind, PermissionResponse};

/// La vista que pide un permiso tiene delante el lector de códigos: es la
/// ventana principal y el núcleo dice que lo tiene abierto. `reader` es lo
/// que dice el núcleo, o `None` si el estado compartido aún no existe.
pub(crate) fn reader_is_shown(label: &str, reader: Option<bool>) -> bool {
    label == MAIN_WINDOW && reader == Some(true)
}

/// Decide una petición de permiso de la vista web. `reader_open` lo fija el
/// núcleo: la interfaz no puede abrir la cámara por su cuenta.
pub(crate) fn decide(kind: PermissionKind, reader_open: bool) -> PermissionResponse {
    let camera = matches!(kind, PermissionKind::Camera);
    if camera && reader_open {
        tracing::info!(
            event_name = "camera.permission",
            kind = "camera",
            result = "allowed",
            "Cámara concedida a la vista con el lector de códigos abierto"
        );
        return PermissionResponse::Allow;
    }
    tracing::warn!(
        event_name = "camera.permission",
        kind = if camera { "camera" } else { "other" },
        result = "denied",
        "Permiso de la vista web denegado"
    );
    PermissionResponse::Deny
}

/// WebKitGTK trae desactivada la captura de medios: sin este ajuste la vista
/// no ofrece cámara. El permiso de cada uso lo sigue decidiendo [`decide`].
#[cfg(target_os = "linux")]
pub(crate) fn enable(window: &tauri::WebviewWindow) {
    use webkit2gtk::{SettingsExt, WebViewExt};
    let scheduled = window.with_webview(|webview| {
        if let Some(settings) = webview.inner().settings() {
            settings.set_enable_media_stream(true);
        }
    });
    if scheduled.is_err() {
        tracing::warn!(
            event_name = "camera.unavailable",
            reason = "webview",
            "No se pudo preparar la captura de cámara; queda el intercambio por archivo"
        );
    }
}

#[cfg(test)]
mod tests;
