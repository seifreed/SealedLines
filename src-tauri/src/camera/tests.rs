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
fn la_camara_se_concede_con_el_lector_abierto() {
    let (decisions, events) = capture(every_request);
    assert_eq!(decisions[0], PermissionResponse::Allow);
    let logged = named(&events, "camera.permission");
    assert_eq!(logged[0]["level"], "INFO");
    assert_eq!(logged[0]["result"], "allowed");
}

#[test]
fn la_camara_sin_lector_se_deniega_con_aviso() {
    let (decisions, events) = capture(every_request);
    assert_eq!(decisions[1], PermissionResponse::Deny);
    let logged = named(&events, "camera.permission");
    assert_eq!(logged[1]["level"], "WARN");
    assert_eq!(logged[1]["kind"], "camera");
    assert_eq!(logged[1]["result"], "denied");
}

#[test]
fn cualquier_otro_permiso_se_deniega_y_se_anota_sin_decir_cual() {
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
fn cada_decision_se_anota_una_vez_y_sin_redactar() {
    let (_, events) = capture(every_request);
    let logged = named(&events, "camera.permission");
    assert_eq!(logged.len(), 7);
    assert!(!format!("{events:?}").contains("[redacted]"));
}
