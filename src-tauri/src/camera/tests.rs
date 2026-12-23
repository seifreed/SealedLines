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
