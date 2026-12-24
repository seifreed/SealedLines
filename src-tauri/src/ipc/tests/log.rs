//! Lo que el adaptador deja en el registro: motivos, avisos y su componente, sin redactar
//! porque solo son palabras fijas.
use super::super::*;
use super::serde_json_text;
use crate::setup::platform;
use sealedlines_diagnostics::testing::{capture, named};

const REASONS: [&str; 8] = [
    reason::WINDOW_CLOSED,
    reason::SUSPEND,
    reason::SESSION_LOCK,
    reason::SESSION_INACTIVE,
    reason::MONITOR_LOST,
    reason::POWER_MONITOR,
    reason::SESSION_END,
    reason::DISPLAY_OFF,
];

#[test]
fn revocation_reasons_are_fixed_words() {
    let reasons = REASONS;
    assert_eq!(
        reasons,
        [
            "window_closed",
            "suspend",
            "session_lock",
            "session_inactive",
            "monitor_lost",
            "power_monitor",
            "session_end",
            "display_off",
        ]
    );
}

#[test]
fn each_revocation_reason_is_logged_unredacted() {
    let reasons = REASONS;
    let ((), events) = capture(|| {
        for reason in reasons {
            log_revoke(reason, RevokeLock::Locked);
        }
    });
    let logged: Vec<_> = named(&events, "session.revoked")
        .iter()
        .map(|event| event["reason"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(logged, reasons);
    let text = serde_json_text(&events);
    assert!(!text.contains("[redacted]"), "{text}");
}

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
    let text = serde_json_text(&events);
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
    let text = serde_json_text(&events);
    assert!(!text.contains("[redacted]"), "{text}");
    assert!(!text.contains("otra"));
}

#[test]
fn start_notes_version_and_platform_unredacted() {
    let ((), events) = capture(|| {
        tracing::info!(
            event_name = "app.started",
            version = env!("CARGO_PKG_VERSION"),
            platform = platform().as_str(),
            "Aplicación iniciada"
        );
    });
    assert_eq!(events[0]["platform"], platform().as_str());
    assert_eq!(events[0]["version"], env!("CARGO_PKG_VERSION"));
}

#[test]
fn adapter_events_keep_their_component() {
    let ((), events) = capture(|| {
        log_ui_error(UiErrorKind::Render);
        log_ui_error(UiErrorKind::IpcRejected);
        log_revoke(reason::SUSPEND, RevokeLock::Recovered);
        emit_failed("privacy-lock");
        assert!(!authorized("otra", "dispatch"));
        log_controller_poisoned(&AtomicBool::new(false));
    });
    assert_eq!(events.len(), 7);
    for event in &events {
        assert_eq!(event["component"], "sealedlines", "{event}");
    }
}
