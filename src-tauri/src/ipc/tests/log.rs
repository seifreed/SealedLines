//! Lo que la frontera con la vista web deja en el registro: avisos, ventanas
//! y su componente, sin redactar porque solo son palabras fijas.
use super::*;
use crate::test_support::logged_json;
use sealedlines_diagnostics::testing::{capture, named};

#[test]
fn notice_that_does_not_reach_the_interface_notes_which_it_was() {
    let ((), events) = capture(|| {
        emit_failed("privacy-lock");
        emit_failed("vault-status");
    });
    let kinds: Vec<_> = named(&events, "ipc.emit_failed")
        .iter()
        .map(|event| event["kind"].clone())
        .collect();
    assert_eq!(kinds, ["privacy-lock", "vault-status"]);
    let text = logged_json(&events);
    assert!(!text.contains("[redacted]"), "{text}");
}

#[test]
fn only_the_main_window_is_authorized_and_the_rejection_does_not_name_it() {
    let ((), events) = capture(|| {
        assert!(!authorized("otra", "dispatch"));
        assert!(!authorized("otra", "report_ui_error"));
        assert!(authorized("main", "dispatch"));
    });
    let refused = named(&events, "ipc.unauthorized_window");
    assert_eq!(refused.len(), 2);
    assert_eq!(refused[0]["level"], "WARN");
    assert_eq!(refused[1]["command"], "report_ui_error");
    let text = logged_json(&events);
    assert!(!text.contains("[redacted]"), "{text}");
    assert!(!text.contains("otra"));
}

/// Los eventos de la frontera (`ui.error`, `ipc.emit_failed` e
/// `ipc.unauthorized_window`) llevan el componente del adaptador, no el del
/// módulo que los emite. Los de la sesión, en `session/tests/log.rs`.
#[test]
fn boundary_events_keep_their_component() {
    let ((), events) = capture(|| {
        log_ui_error(UiErrorKind::Render);
        log_ui_error(UiErrorKind::IpcRejected);
        emit_failed("privacy-lock");
        assert!(!authorized("otra", "dispatch"));
    });
    assert_eq!(events.len(), 4);
    for event in &events {
        assert_eq!(event["component"], "sealedlines", "{event}");
    }
}
