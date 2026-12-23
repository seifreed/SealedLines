//! Capa de diagnóstico: forma del evento, niveles, operaciones y destinos.

use std::io;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use sealedlines_diagnostics::testing::{capture, capture_lines, health, named, new_correlation_id};
use sealedlines_diagnostics::{Config, DiagnosticsLayer, Format, Sink};
use serde_json::Value;
use tracing::level_filters::LevelFilter;
use tracing_subscriber::layer::SubscriberExt;

/// Registro en JSON que solo admite avisos y errores.
fn warn_level() -> Config {
    Config {
        level: LevelFilter::WARN,
        format: Format::Json,
        ..Config::default()
    }
}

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
    assert_eq!(event["component"], "sealedlines_layer");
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
fn el_nivel_configurado_descarta_los_eventos_inferiores() {
    let config = warn_level();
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
}

#[test]
fn el_nivel_off_no_escribe_ni_los_errores() {
    let config = warn_level();
    let off = Config {
        level: LevelFilter::OFF,
        ..config
    };
    let ((), lines) = capture_lines(&off, || tracing::error!(event_name = "a.error", "e"));
    assert!(lines.is_empty());
}

#[test]
fn el_identificador_de_correlacion_es_aleatorio_y_de_32_caracteres() {
    let id = new_correlation_id();
    assert_eq!(id.len(), 32);
    assert_ne!(id, new_correlation_id());
}

#[test]
fn la_operacion_que_falla_propaga_correlacion_y_cierra_con_aviso_y_duracion() {
    let id = new_correlation_id();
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
}

#[test]
fn la_operacion_sin_resultado_anotado_cierra_como_correcta() {
    let ((), events) = capture(|| {
        let _ok = tracing::info_span!("operation", operation = "status").entered();
    });
    assert_eq!(events[0]["outcome"], "ok");
    assert_eq!(events[0]["level"], "INFO");
}

#[test]
fn un_evento_fuera_de_una_operacion_no_lleva_correlacion() {
    let ((), events) = capture(|| tracing::info!(event_name = "x.y", "fuera"));
    assert!(
        events[0].get("correlation_id").is_none(),
        "no se inventan identificadores"
    );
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
