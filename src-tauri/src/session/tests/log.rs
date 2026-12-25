//! Lo que la sesión deja en el registro: los motivos de una revocación y su
//! componente, sin redactar porque solo son palabras fijas.
use super::*;
use crate::test_support::logged_json;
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
    assert_eq!(
        REASONS,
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
    let ((), events) = capture(|| {
        for reason in REASONS {
            log_revoke(reason, RevokeLock::Locked);
        }
    });
    let logged: Vec<_> = named(&events, "session.revoked")
        .iter()
        .map(|event| event["reason"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(logged, REASONS);
    let text = logged_json(&events);
    assert!(!text.contains("[redacted]"), "{text}");
}

/// Los cuatro eventos que la sesión escribe (`session.revoked`,
/// `session.revoke_after_poison`, `session.revoke_pending` e
/// `ipc.controller_poisoned`) llevan el componente del adaptador, no el del
/// módulo que los emite.
#[test]
fn session_events_keep_their_component() {
    let ((), events) = capture(|| {
        log_revoke(reason::SUSPEND, RevokeLock::Recovered);
        log_revoke(reason::SUSPEND, RevokeLock::Busy);
        log_controller_poisoned(&AtomicBool::new(false));
    });
    let names: Vec<_> = events.iter().map(|event| &event["event_name"]).collect();
    assert_eq!(
        names,
        [
            "session.revoked",
            "session.revoke_after_poison",
            "session.revoked",
            "session.revoke_pending",
            "ipc.controller_poisoned",
        ]
    );
    for event in &events {
        assert_eq!(event["component"], "sealedlines", "{event}");
    }
}
