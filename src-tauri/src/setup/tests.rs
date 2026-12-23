use super::*;
use sealedlines_diagnostics::testing::capture;

#[test]
fn el_fallo_de_arranque_solo_deja_una_palabra_fija() {
    let private = "/Users/CENTINELA/secreto";
    let cases = [
        (
            tauri::Error::Io(std::io::Error::other(private.to_owned())),
            "io",
        ),
        (
            tauri::Error::CurrentDir(std::io::Error::other(private.to_owned())),
            "io",
        ),
        (tauri::Error::AssetNotFound(private.into()), "asset"),
        (
            tauri::Error::WindowLabelAlreadyExists(private.into()),
            "window",
        ),
        (
            tauri::Error::WebviewLabelAlreadyExists(private.into()),
            "webview",
        ),
        (
            tauri::Error::PluginInitialization(private.into(), private.into()),
            "plugin",
        ),
        (tauri::Error::NonUtf8Path(private.into()), "path"),
        (tauri::Error::FailedToReceiveMessage, "other"),
    ];
    for (error, token) in cases {
        assert_eq!(start_error_token(&error), token);
        let ((), events) = capture(|| {
            tracing::error!(
                event_name = "app.start_failed",
                error_type = start_error_token(&error),
                "No se pudo iniciar SealedLines"
            );
        });
        assert_eq!(events[0]["error_type"], token);
        let text = serde_json_text(&events);
        assert!(!text.contains("CENTINELA") && !text.contains("[redacted]"));
    }
}

fn serde_json_text<T: std::fmt::Debug>(events: &[T]) -> String {
    format!("{events:?}")
}
