//! Capa de diagnóstico: forma del evento, niveles, operaciones y destinos.

use std::io;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use sealedlines_diagnostics::testing::{
    TestClock, capture, capture_lines, capture_lines_at, named, new_correlation_id,
};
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
fn structured_event_has_normalized_fields() {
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
fn configured_level_discards_lower_events() {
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
fn level_off_writes_not_even_errors() {
    let config = warn_level();
    let off = Config {
        level: LevelFilter::OFF,
        ..config
    };
    let ((), lines) = capture_lines(&off, || tracing::error!(event_name = "a.error", "e"));
    assert!(lines.is_empty());
}

#[test]
fn correlation_id_is_random_and_32_characters_long() {
    let id = new_correlation_id();
    assert_eq!(id.len(), 32);
    assert_ne!(id, new_correlation_id());
}

#[test]
fn failed_operation_propagates_correlation_and_closes_with_a_warning_and_duration() {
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
    assert_eq!(done[0]["message"], "Operación terminada");
    assert!(done[0]["duration_ms"].is_u64());
}

/// De la operación, un evento hereda su nombre y su correlación y nada más:
/// el resultado y el código de error son del cierre, no de cada evento.
#[test]
fn event_inside_an_operation_inherits_only_its_name_and_correlation() {
    let id = new_correlation_id();
    let ((), events) = capture(|| {
        let span = tracing::info_span!(
            "operation",
            operation = "commit",
            correlation_id = %id,
            outcome = "error",
            error_code = "VAULT_WRITE",
            kind = "initial",
        );
        let _entered = span.enter();
        tracing::info!(event_name = "outbox.reserve", "Reserva");
    });
    let reserve = named(&events, "outbox.reserve")[0];
    assert_eq!(reserve["operation"], "commit");
    assert_eq!(reserve["correlation_id"], id.as_str());
    for field in ["outcome", "error_code", "kind"] {
        assert!(reserve.get(field).is_none(), "{field}");
    }
    let done = named(&events, "operation.completed")[0];
    assert_eq!(done["error_code"], "VAULT_WRITE");
    assert_eq!(done["kind"], "initial");
}

/// Con una operación dentro de otra, el evento es de la de dentro: hereda su
/// nombre y su correlación, no los de la que la envuelve.
#[test]
fn event_inside_nested_operations_belongs_to_the_innermost() {
    let ((), events) = capture(|| {
        let outer = tracing::info_span!("operation", operation = "outer", correlation_id = "aaa");
        let _outer = outer.enter();
        let inner = tracing::info_span!("operation", operation = "inner", correlation_id = "bbb");
        let _inner = inner.enter();
        tracing::info!(event_name = "outbox.reserve", "Reserva");
    });
    let reserve = named(&events, "outbox.reserve")[0];
    assert_eq!(reserve["operation"], "inner");
    assert_eq!(reserve["correlation_id"], "bbb");
}

/// El registro está completo solo si no perdió nada por ninguna de las
/// cuatro vías: una escritura rechazada, un evento descartado, una línea sin
/// sitio en el búfer o una que no cabía en el archivo del día.
#[test]
fn registry_is_complete_only_when_nothing_was_lost_in_any_way() {
    use sealedlines_diagnostics::testing::Health;
    let whole = Health {
        write_failures: 0,
        suppressed: 0,
        dropped_lines: 0,
        capped_lines: 0,
    };
    assert!(whole.is_complete());
    for lost in [
        Health {
            write_failures: 1,
            ..whole
        },
        Health {
            suppressed: 1,
            ..whole
        },
        Health {
            dropped_lines: 1,
            ..whole
        },
        Health {
            capped_lines: 1,
            ..whole
        },
    ] {
        assert!(!lost.is_complete(), "{lost:?}");
    }
}

#[test]
fn operation_without_a_recorded_outcome_closes_as_ok() {
    let ((), events) = capture(|| {
        let _ok = tracing::info_span!("operation", operation = "status").entered();
    });
    assert_eq!(events[0]["outcome"], "ok");
    assert_eq!(events[0]["level"], "INFO");
}

#[test]
fn event_outside_an_operation_carries_no_correlation() {
    let ((), events) = capture(|| tracing::info!(event_name = "x.y", "fuera"));
    assert!(
        events[0].get("correlation_id").is_none(),
        "no se inventan identificadores"
    );
}

#[test]
fn concurrent_threads_produce_whole_lines() {
    let ((), events) = capture(|| {
        let dispatch = tracing::dispatcher::get_default(Clone::clone);
        std::thread::scope(|scope| {
            for thread in 0..8_u64 {
                let dispatch = dispatch.clone();
                scope.spawn(move || {
                    tracing::dispatcher::with_default(&dispatch, || {
                        for _ in 0..250 {
                            let _op =
                                tracing::info_span!("operation", operation = "t", count = thread)
                                    .entered();
                            tracing::info!(event_name = "concurrent", count = thread, "x");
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
fn failing_sink_does_not_affect_the_application() {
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
    let layer = DiagnosticsLayer::new(vec![broken], &config);
    let monitor = layer.monitor();
    let subscriber = tracing_subscriber::registry().with(layer);
    let value = tracing::subscriber::with_default(subscriber, || {
        tracing::error!(event_name = "x.y", "uno");
        tracing::error!(event_name = "x.z", "dos");
        7
    });
    assert_eq!(value, 7);
    assert_eq!(attempts.load(Ordering::SeqCst), 2);
    assert_eq!(monitor.health().write_failures, 2);
}

/// Los campos numéricos y lógicos conservan su tipo en la línea.
#[test]
fn numeric_and_boolean_fields_keep_their_type() {
    let ((), events) = capture(|| {
        tracing::info!(
            event_name = "campos.tipos",
            bytes = 42_u64,
            count = -3_i64,
            duration_ms = 1.5_f64,
            file = true,
            "Evento ficticio"
        );
    });
    let event = &events[0];
    assert_eq!(event["bytes"], 42);
    assert_eq!(event["count"], -3);
    assert_eq!(event["duration_ms"], 1.5);
    assert_eq!(event["file"], true);
}

/// En texto, la cabecera lleva la hora, el nivel, el componente, el nombre y
/// el mensaje; detrás va cada campo propio del evento una sola vez. Ni el
/// servicio ni el entorno, que son iguales en todas las líneas, se repiten.
#[test]
fn text_line_is_the_head_followed_by_the_fields_of_the_event_only() {
    let config = Config {
        level: LevelFilter::TRACE,
        format: Format::Text,
        ..Config::default()
    };
    let ((), lines) = capture_lines(&config, || {
        tracing::warn!(
            target: "sealedlines::prueba",
            event_name = "x.y",
            reason = "limit",
            count = 3,
            "Mensaje sintético"
        );
    });
    let line = lines.strip_suffix('\n').unwrap();
    let (timestamp, rest) = line.split_once(' ').unwrap();
    assert!(timestamp.ends_with('Z'), "{timestamp}");
    let (head, fields) = rest.split_once(" Mensaje sintético").unwrap();
    assert_eq!(head, "WARN  prueba x.y");
    let mut fields: Vec<_> = fields.split_whitespace().collect();
    fields.sort_unstable();
    assert_eq!(fields, ["count=3", "reason=limit"]);
}

/// En texto, lo que falta en la cabecera deja un guion en su sitio, y cada
/// campo va separado del anterior por un espacio, sea texto o número.
#[test]
fn text_line_marks_what_is_missing_and_separates_every_field() {
    let config = Config {
        level: LevelFilter::TRACE,
        format: Format::Text,
        ..Config::default()
    };
    let ((), lines) = capture_lines(&config, || {
        tracing::warn!(target: "sealedlines::prueba", bytes = 7, count = 3, "Sin nombre");
        tracing::warn!(target: "sealedlines::prueba", event_name = "x.y", kind = "initial");
    });
    let without_timestamp: Vec<_> = lines
        .lines()
        .map(|line| line.split_once(' ').unwrap().1)
        .collect();
    assert_eq!(
        without_timestamp,
        [
            "WARN  prueba - Sin nombre bytes=7 count=3",
            "WARN  prueba x.y - kind=initial"
        ]
    );
}

/// El componente es lo que sigue al último `::` del objetivo: dos puntos
/// sueltos no separan nada.
#[test]
fn component_is_what_follows_the_last_double_colon_of_the_target() {
    let ((), events) = capture(|| {
        tracing::info!(target: "sealedlines::prueba:uno", event_name = "x.y", "x");
        tracing::info!(target: "sealedlines", event_name = "x.z", "x");
        tracing::info!(target: "sealedlines::uno::dos", event_name = "x.w", "x");
    });
    assert_eq!(events[0]["component"], "prueba:uno");
    assert_eq!(events[1]["component"], "sealedlines");
    assert_eq!(events[2]["component"], "dos");
}

/// La duración de una operación es el tiempo del reloj entre que se abre y
/// se cierra, en milisegundos enteros.
#[test]
fn operation_closes_with_the_time_it_took_in_milliseconds() {
    let config = Config {
        level: LevelFilter::TRACE,
        format: Format::Json,
        ..Config::default()
    };
    let clock = TestClock::default();
    let ((), lines) = capture_lines_at(&config, &clock, || {
        let _open = tracing::info_span!("operation", operation = "status").entered();
        clock.advance(std::time::Duration::from_micros(1_500_900));
    });
    let done: Value = serde_json::from_str(lines.trim_end()).unwrap();
    assert_eq!(done["event_name"], "operation.completed");
    assert_eq!(done["duration_ms"], 1500);
}

/// La captura de las pruebas ve hasta el detalle más fino, sea cual sea el
/// nivel por omisión de la compilación.
#[test]
fn test_capture_keeps_every_level_down_to_trace() {
    let ((), events) = capture(|| tracing::trace!(event_name = "x.y", "detalle"));
    assert_eq!(events.len(), 1);
    assert_eq!(events[0]["level"], "TRACE");
}
