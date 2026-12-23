//! Cámara de la vista web: solo se concede mientras el núcleo tiene abierto el
//! lector de códigos. Cualquier otro permiso de la vista web se deniega.
use tauri::webview::{PermissionKind, PermissionResponse};

/// Decide una petición de permiso de la vista web. `reader_open` lo fija el
/// núcleo: la interfaz no puede abrir la cámara por su cuenta.
pub fn decide(kind: PermissionKind, reader_open: bool) -> PermissionResponse {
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
pub fn enable(window: &tauri::WebviewWindow) {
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
mod tests {
    use super::*;
    use sealedlines_diagnostics::testing::{capture, named};

    #[test]
    fn la_camara_solo_se_concede_con_el_lector_abierto() {
        let (decisions, events) = capture(|| {
            [
                decide(PermissionKind::Camera, true),
                decide(PermissionKind::Camera, false),
                decide(PermissionKind::Microphone, true),
                decide(PermissionKind::DisplayCapture, true),
                decide(PermissionKind::Geolocation, true),
                decide(PermissionKind::ClipboardRead, true),
                decide(PermissionKind::Notifications, false),
            ]
        });
        assert_eq!(decisions[0], PermissionResponse::Allow);
        assert!(
            decisions[1..]
                .iter()
                .all(|d| *d == PermissionResponse::Deny)
        );
        let logged = named(&events, "camera.permission");
        assert_eq!(logged.len(), 7);
        assert_eq!(logged[0]["level"], "INFO");
        assert_eq!(logged[0]["result"], "allowed");
        assert_eq!(logged[1]["level"], "WARN");
        assert_eq!(logged[1]["kind"], "camera");
        assert_eq!(logged[1]["result"], "denied");
        assert!(logged[2..].iter().all(|e| e["kind"] == "other"));
        assert!(!format!("{events:?}").contains("[redacted]"));
    }
}
