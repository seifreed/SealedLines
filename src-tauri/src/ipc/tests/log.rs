//! Lo que el adaptador deja en el registro: motivos, avisos y su componente, sin redactar
//! porque solo son palabras fijas.
use super::super::*;
use super::serde_json_text;
use crate::setup::platform;
use sealedlines_diagnostics::testing::{capture, named};

const REASONS: [&str; 6] = [
    reason::WINDOW_CLOSED,
    reason::SUSPEND,
    reason::SESSION_LOCK,
    reason::SESSION_INACTIVE,
    reason::MONITOR_LOST,
    reason::POWER_MONITOR,
];

#[test]
fn los_motivos_de_revocacion_son_palabras_fijas() {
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
        ]
    );
}

#[test]
fn cada_motivo_de_revocacion_sale_sin_redactar() {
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
fn un_aviso_que_no_llega_a_la_interfaz_anota_cual_era() {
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
fn solo_la_ventana_principal_esta_autorizada_y_el_rechazo_no_la_nombra() {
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
fn el_arranque_anota_version_y_plataforma_sin_redactar() {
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
fn los_eventos_del_adaptador_conservan_su_componente() {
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
