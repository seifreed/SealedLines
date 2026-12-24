//! Lo que el arranque deja en el registro, con las funciones que lo anotan
//! en producción.
use super::*;
use crate::test_support::logged_json;
use sealedlines_diagnostics::testing::{capture, named};

#[test]
fn start_failure_leaves_only_a_fixed_word() {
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
        let ((), events) = capture(|| log_start_failed(&error));
        let failed = named(&events, "app.start_failed");
        assert_eq!(failed.len(), 1);
        assert_eq!(failed[0]["error_type"], token);
        assert_eq!(failed[0]["level"], "ERROR");
        assert_eq!(failed[0]["component"], "sealedlines");
        let text = logged_json(&events);
        assert!(!text.contains("CENTINELA") && !text.contains("secreto"));
        assert!(!text.contains("[redacted]"), "{text}");
    }
}

/// El arranque anota versión y plataforma tal cual: son palabras fijas y no
/// hay nada que ocultar en ellas.
#[test]
fn start_notes_version_and_platform_unredacted() {
    let ((), events) = capture(log_started);
    let started = named(&events, "app.started");
    assert_eq!(started.len(), 1);
    assert_eq!(started[0]["platform"], platform().as_str());
    assert_eq!(started[0]["version"], env!("CARGO_PKG_VERSION"));
    assert_eq!(started[0]["component"], "sealedlines");
    assert!(!logged_json(&events).contains("[redacted]"));
}
