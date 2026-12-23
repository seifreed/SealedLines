//! Capa de diagnóstico: lo que no puede llegar al registro. Valores libres, campos
//! desconocidos, identificadores, saltos de línea y eventos de otras bibliotecas.

use std::io;

use sealedlines_diagnostics::testing::{SAFE_FIELDS, capture, capture_lines};
use sealedlines_diagnostics::{Config, Format};
use tracing::level_filters::LevelFilter;

const SECRET: &str = "frase de acceso muy secreta";

#[test]
fn campos_desconocidos_y_valores_libres_se_redactan() {
    let ((), events) = capture(|| {
        tracing::info!(
            event_name = "delivery.export",
            phrase = SECRET,
            path = "/Users/alguien/Documentos/chat.txt",
            reason = SECRET,
            error_type = ?io::Error::other(SECRET),
            "Entrega"
        );
    });
    let line = events[0].to_string();
    assert!(!line.contains(SECRET), "{line}");
    assert!(!line.contains("alguien"), "{line}");
    assert_eq!(events[0]["phrase"], "[redacted]");
    assert_eq!(events[0]["path"], "[redacted]");
    assert_eq!(
        events[0]["reason"], "[redacted]",
        "un campo permitido solo admite identificadores"
    );
    assert_eq!(events[0]["error_type"], "[redacted]");
}

#[test]
fn los_campos_permitidos_no_incluyen_contenido_ni_identificadores() {
    assert!(!SAFE_FIELDS.iter().any(|f| {
        [
            "phrase",
            "path",
            "text",
            "alias",
            "label",
            "id",
            "receipt_id",
            "query",
        ]
        .contains(f)
    }));
}

#[test]
fn no_se_pueden_inyectar_lineas_ni_secuencias_de_terminal() {
    let hostile =
        "ok\n{\"level\":\"ERROR\",\"event_name\":\"falso\"}\r\u{1b}[31m\u{9b}\u{202e}\u{2028}fin";
    let config = Config {
        level: LevelFilter::TRACE,
        format: Format::Json,
        ..Config::default()
    };
    for format in [Format::Json, Format::Text] {
        let config = Config {
            format,
            ..config.clone()
        };
        let ((), lines) = capture_lines(&config, || {
            tracing::warn!(event_name = "x.y", reason = hostile, "{hostile}");
        });
        assert_eq!(lines.lines().count(), 1, "una sola línea: {lines:?}");
        assert_eq!(lines.matches('\n').count(), 1);
        for forbidden in ['\r', '\u{1b}', '\u{9b}', '\u{202e}', '\u{2028}'] {
            assert!(!lines.contains(forbidden), "{forbidden:?} en {lines:?}");
        }
    }
}

#[test]
fn un_mensaje_largo_se_corta_a_doscientos_bytes() {
    let long = "a".repeat(5000);
    let ((), events) = capture(|| tracing::info!(event_name = "x.y", "{long}"));
    assert_eq!(events[0]["message"].as_str().unwrap().len(), 200);
}

#[test]
fn los_eventos_de_bibliotecas_de_terceros_no_llegan_al_registro() {
    const FOREIGN: &str = "uid=501 /run/user/501/bus Marc";
    let ((), events) = capture(|| {
        // Misma forma que un aviso real de una biblioteca de D-Bus.
        tracing::warn!(target: "zbus::connection", "Failed to remove match rule: {FOREIGN}");
        tracing::error!(target: "tokio::runtime", event_name = "falso", path = FOREIGN, "x");
        let span = tracing::info_span!(target: "hyper::client", "operation", operation = "ajena");
        span.in_scope(|| tracing::info!(target: "zbus", "Acquired name `{FOREIGN}`"));
        drop(span);
        tracing::info!(event_name = "propio", "sí llega");
    });
    assert_eq!(events.len(), 1, "{events:?}");
    assert_eq!(events[0]["event_name"], "propio");
    // Trozos que solo están en el texto ajeno. No se busca «501» a secas:
    // la marca de tiempo del evento propio puede traerlo en sus milisegundos.
    let written = serde_json::to_string(&events).unwrap();
    for fragment in ["uid=", "/run/user", "bus Marc"] {
        assert!(!written.contains(fragment), "{fragment}");
    }
}

const UUID: &str = "3f2b8c1e-5a4d-4e6f-9a7b-0c1d2e3f4a5b";
const HEX: &str = "3f2b8c1e5a4d4e6f9a7b0c1d2e3f4a5b";
const RECEIPT: &str = "Zm9vYmFyYmF6cXV4Zm9vYmFyYmF6cXV4Zm9vYmFyYmF6cQ";

#[test]
fn un_valor_con_forma_de_identificador_se_redacta_en_un_campo_permitido() {
    let (uuid, hex, receipt) = (UUID, HEX, RECEIPT);
    let ((), events) = capture(|| {
        tracing::info!(
            event_name = "x.y",
            kind = uuid,
            reason = hex,
            result = receipt,
            "x"
        );
    });
    for field in ["kind", "reason", "result"] {
        assert_eq!(events[0][field], "[redacted]", "{field}");
    }
}

#[test]
fn un_valor_con_forma_de_identificador_pasa_como_correlacion() {
    let hex = HEX;
    let ((), events) = capture(|| {
        tracing::info!(
            event_name = "x.z",
            correlation_id = hex,
            kind = "initial",
            "x"
        );
    });
    assert_eq!(events[0]["correlation_id"], hex);
    assert_eq!(events[0]["kind"], "initial");
}
