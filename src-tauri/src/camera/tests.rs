use super::*;
use sealedlines_diagnostics::testing::{capture, named};

/// Las siete peticiones que cubren la política: cámara con y sin lector, y cinco permisos
/// que nunca se conceden. Devuelve las decisiones en ese orden; quien la llama captura
/// los eventos.
fn every_request() -> [PermissionResponse; 7] {
    [
        decide(PermissionKind::Camera, true),
        decide(PermissionKind::Camera, false),
        decide(PermissionKind::Microphone, true),
        decide(PermissionKind::DisplayCapture, true),
        decide(PermissionKind::Geolocation, true),
        decide(PermissionKind::ClipboardRead, true),
        decide(PermissionKind::Notifications, false),
    ]
}

#[test]
fn camera_is_granted_with_the_reader_open() {
    let (decisions, events) = capture(every_request);
    assert_eq!(decisions[0], PermissionResponse::Allow);
    let logged = named(&events, "camera.permission");
    assert_eq!(logged[0]["level"], "INFO");
    assert_eq!(logged[0]["result"], "allowed");
    assert_eq!(logged[0]["kind"], "camera");
}

#[test]
fn camera_without_the_reader_is_denied_with_a_warning() {
    let (decisions, events) = capture(every_request);
    assert_eq!(decisions[1], PermissionResponse::Deny);
    let logged = named(&events, "camera.permission");
    assert_eq!(logged[1]["level"], "WARN");
    assert_eq!(logged[1]["kind"], "camera");
    assert_eq!(logged[1]["result"], "denied");
}

#[test]
fn any_other_permission_is_denied_and_noted_without_naming_it() {
    let (decisions, events) = capture(every_request);
    assert!(
        decisions[1..]
            .iter()
            .all(|d| *d == PermissionResponse::Deny)
    );
    let logged = named(&events, "camera.permission");
    assert!(logged[2..].iter().all(|e| e["kind"] == "other"));
}

#[test]
fn each_decision_is_noted_once_and_unredacted() {
    let (_, events) = capture(every_request);
    let logged = named(&events, "camera.permission");
    assert_eq!(logged.len(), 7);
    assert!(!format!("{events:?}").contains("[redacted]"));
}

/// Solo la ventana principal, y solo mientras el núcleo tiene abierto el
/// lector, cuenta como vista con el lector delante.
#[test]
fn only_the_main_window_with_the_reader_open_shows_the_reader() {
    assert!(reader_is_shown("main", Some(true)));
    assert!(!reader_is_shown("main", Some(false)));
    assert!(!reader_is_shown("main", None));
    assert!(!reader_is_shown("otra", Some(true)));
    assert!(!reader_is_shown("", Some(true)));
}
