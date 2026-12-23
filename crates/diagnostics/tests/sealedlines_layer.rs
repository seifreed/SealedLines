use std::io;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use sealedlines_diagnostics::testing::{capture, capture_lines, named};
use sealedlines_diagnostics::{
    Config, DiagnosticsLayer, Format, SAFE_FIELDS, Sink, health, new_correlation_id,
};
use serde_json::Value;
use tracing::level_filters::LevelFilter;
use tracing_subscriber::layer::SubscriberExt;

const SECRET: &str = "frase de acceso muy secreta";

#[test]
fn evento_estructurado_con_campos_normalizados() {
    let ((), events) = capture(|| {
        tracing::info!(
            event_name = "vault.open",
            mode = "source",
            bytes = 42_u64,
            "Almacén abierto"
        );
    });
    assert_eq!(events.len(), 1);
    let event = &events[0];
    assert_eq!(event["level"], "INFO");
    assert_eq!(event["service"], "sealedlines");
    assert_eq!(event["component"], "diagnostics");
    assert_eq!(event["event_name"], "vault.open");
    assert_eq!(event["message"], "Almacén abierto");
    assert_eq!(event["mode"], "source");
    assert_eq!(event["bytes"], 42);
    assert!(["development", "production"].contains(&event["environment"].as_str().unwrap()));
    let timestamp = event["timestamp"].as_str().unwrap();
    assert!(
        timestamp.ends_with('Z') && timestamp.contains('T'),
        "UTC RFC 3339"
    );
}

#[test]
fn el_nivel_configurado_filtra_los_eventos() {
    let config = Config {
        level: LevelFilter::WARN,
        format: Format::Json,
        ..Config::default()
    };
    let ((), lines) = capture_lines(&config, || {
        tracing::trace!(event_name = "a.trace", "t");
        tracing::debug!(event_name = "a.debug", "d");
        tracing::info!(event_name = "a.info", "i");
        tracing::warn!(event_name = "a.warn", "w");
        tracing::error!(event_name = "a.error", "e");
    });
    let names: Vec<_> = lines
        .lines()
        .map(|l| serde_json::from_str::<Value>(l).unwrap()["event_name"].clone())
        .collect();
    assert_eq!(names, ["a.warn", "a.error"]);
    let off = Config {
        level: LevelFilter::OFF,
        ..config
    };
    let ((), lines) = capture_lines(&off, || tracing::error!(event_name = "a.error", "e"));
    assert!(lines.is_empty());
}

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
    let long = "a".repeat(5000);
    let ((), events) = capture(|| tracing::info!(event_name = "x.y", "{long}"));
    assert_eq!(events[0]["message"].as_str().unwrap().len(), 200);
}

#[test]
fn la_operacion_propaga_correlacion_y_cierra_con_duracion() {
    let id = new_correlation_id();
    assert_eq!(id.len(), 32);
    assert_ne!(id, new_correlation_id());
    let ((), events) = capture(|| {
        let span = tracing::info_span!(
            "operation",
            operation = "commit",
            correlation_id = %id,
            outcome = tracing::field::Empty,
            error_code = tracing::field::Empty,
        );
        let _entered = span.enter();
        tracing::debug!(event_name = "outbox.reserve", bytes = 10_u64, "Reserva");
        inner();
        span.record("outcome", "error");
        span.record("error_code", "VAULT_WRITE");
    });
    fn inner() {
        let nested = tracing::debug_span!("step");
        let _entered = nested.enter();
        tracing::warn!(
            event_name = "file.write",
            step = "persist",
            "Escritura rechazada"
        );
    }
    assert_eq!(events.len(), 3, "{events:?}");
    for event in &events {
        assert_eq!(event["correlation_id"], id.as_str());
        assert_eq!(event["operation"], "commit");
    }
    let done = named(&events, "operation.completed");
    assert_eq!(done.len(), 1);
    assert_eq!(done[0]["outcome"], "error");
    assert_eq!(done[0]["error_code"], "VAULT_WRITE");
    assert_eq!(done[0]["level"], "WARN");
    assert!(done[0]["duration_ms"].is_u64());

    let ((), events) = capture(|| {
        let _ok = tracing::info_span!("operation", operation = "status").entered();
    });
    assert_eq!(events[0]["outcome"], "ok");
    assert_eq!(events[0]["level"], "INFO");
    let ((), events) = capture(|| tracing::info!(event_name = "x.y", "fuera"));
    assert!(
        events[0].get("correlation_id").is_none(),
        "no se inventan identificadores"
    );
}

#[test]
fn una_tormenta_de_eventos_se_limita_y_se_avisa() {
    let config = Config {
        level: LevelFilter::TRACE,
        format: Format::Json,
        burst: 5,
        ..Config::default()
    };
    let before = health().suppressed;
    let ((), lines) = capture_lines(&config, || {
        // El límite es por punto de emisión: todos los eventos salen del mismo.
        let emit = || tracing::warn!(event_name = "storm", "repetido");
        for _ in 0..500 {
            emit();
        }
        assert!(
            health().suppressed >= before + 495,
            "se cuenta al descartar"
        );
        std::thread::sleep(std::time::Duration::from_millis(1100));
        emit();
    });
    let events: Vec<Value> = lines
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert_eq!(
        named(&events, "storm").len(),
        6,
        "5 de la ráfaga y 1 tras la ventana"
    );
    let notice = named(&events, "log.suppressed");
    assert_eq!(notice.len(), 1);
    assert_eq!(notice[0]["suppressed"], 495);
    assert!(health().suppressed >= before + 495);
}

#[test]
fn hilos_concurrentes_producen_lineas_integras() {
    let ((), events) = capture(|| {
        let dispatch = tracing::dispatcher::get_default(Clone::clone);
        std::thread::scope(|scope| {
            for thread in 0..8_u64 {
                let dispatch = dispatch.clone();
                scope.spawn(move || {
                    tracing::dispatcher::with_default(&dispatch, || {
                        for _ in 0..250 {
                            let _op =
                                tracing::info_span!("operation", operation = "t", attempt = thread)
                                    .entered();
                            tracing::info!(event_name = "concurrent", attempt = thread, "x");
                        }
                    });
                });
            }
        });
    });
    assert_eq!(named(&events, "concurrent").len(), 2000);
    assert_eq!(named(&events, "operation.completed").len(), 2000);
}

#[test]
fn un_destino_que_falla_no_afecta_a_la_aplicacion() {
    let attempts = Arc::new(AtomicUsize::new(0));
    let counter = attempts.clone();
    let broken = Sink::new(Format::Json, move |_| {
        counter.fetch_add(1, Ordering::SeqCst);
        Err(io::Error::other("disco lleno"))
    });
    let config = Config {
        level: LevelFilter::TRACE,
        ..Config::default()
    };
    let before = health().write_failures;
    let subscriber =
        tracing_subscriber::registry().with(DiagnosticsLayer::new(vec![broken], &config));
    let value = tracing::subscriber::with_default(subscriber, || {
        tracing::error!(event_name = "x.y", "uno");
        tracing::error!(event_name = "x.z", "dos");
        7
    });
    assert_eq!(value, 7);
    assert_eq!(attempts.load(Ordering::SeqCst), 2);
    assert!(health().write_failures >= before + 2);
}

#[test]
fn configuracion_por_entorno_con_valores_seguros_por_defecto() {
    let default = Config::from_lookup(|_| None);
    assert_eq!(
        default.directory, None,
        "sin registro en disco salvo petición expresa"
    );
    assert!(default.invalid.is_empty());
    assert_eq!(default.max_files, 7);

    let absolute = std::env::temp_dir().join("sealedlines-logs");
    let wanted = absolute.to_string_lossy().into_owned();
    let config = Config::from_lookup(|key| match key {
        "SEALEDLINES_LOG_LEVEL" => Some(" Trace ".into()),
        "SEALEDLINES_LOG_FORMAT" => Some("JSON".into()),
        "SEALEDLINES_LOG_DIR" => Some(wanted.clone()),
        "SEALEDLINES_LOG_FILES" => Some("3".into()),
        _ => None,
    });
    assert_eq!(config.level, LevelFilter::TRACE);
    assert_eq!(config.format, Format::Json);
    assert_eq!(config.directory, Some(absolute));
    assert_eq!(config.max_files, 3);
    assert!(config.invalid.is_empty());

    let config = Config::from_lookup(|key| match key {
        "SEALEDLINES_LOG_LEVEL" => Some("ruidoso".into()),
        "SEALEDLINES_LOG_FORMAT" => Some("xml".into()),
        "SEALEDLINES_LOG_DIR" => Some("relativo/logs".into()),
        "SEALEDLINES_LOG_FILES" => Some("0".into()),
        _ => None,
    });
    assert_eq!(config.level, default.level);
    assert_eq!(config.format, default.format);
    assert_eq!(config.directory, None);
    assert_eq!(config.max_files, 7);
    assert_eq!(config.invalid.len(), 4);
    assert_eq!(
        Config::from_lookup(|_| Some("off".into())).level,
        LevelFilter::OFF
    );
}
