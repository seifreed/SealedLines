//! Capa de diagnóstico: límite de ráfaga por punto de emisión y aviso de lo descartado.
//!
//! La ventana del límite se mide con el reloj que recibe la capa: las pruebas que la
//! cruzan adelantan el suyo y no esperan.

use std::time::Duration;

use sealedlines_diagnostics::testing::{TestClock, capture_lines, capture_lines_at, health, named};
use sealedlines_diagnostics::{Config, Format};
use serde_json::Value;
use tracing::level_filters::LevelFilter;

/// Algo más que la ventana de un segundo del límite de ráfaga.
const PAST_THE_WINDOW: Duration = Duration::from_millis(1100);

/// Registro que admite cinco eventos por punto de emisión y ventana.
fn burst_of_five() -> Config {
    Config {
        level: LevelFilter::TRACE,
        format: Format::Json,
        burst: 5,
        ..Config::default()
    }
}

/// Cada línea es un objeto JSON; la que no lo fuera queda como texto y ninguna
/// aserción sobre sus campos la da por buena.
fn events_of(lines: &str) -> Vec<Value> {
    lines
        .lines()
        .map(|l| serde_json::from_str(l).unwrap_or_else(|_| Value::String(l.to_owned())))
        .collect()
}

#[test]
fn burst_of_events_is_limited_and_announced() {
    let config = burst_of_five();
    let before = health().suppressed;
    let clock = TestClock::default();
    let ((), lines) = capture_lines_at(&config, &clock, || {
        // El límite es por punto de emisión: todos los eventos salen del mismo.
        let emit = || tracing::warn!(event_name = "storm", "repetido");
        for _ in 0..500 {
            emit();
        }
        assert!(
            health().suppressed >= before + 495,
            "se cuenta al descartar"
        );
        clock.advance(PAST_THE_WINDOW);
        emit();
    });
    let events = events_of(&lines);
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

/// Otro punto de emisión, pasada la ventana, recoge el aviso pendiente.
#[test]
fn discarded_events_are_reported_by_another_callsite_after_the_window() {
    let config = burst_of_five();
    let clock = TestClock::default();
    let ((), lines) = capture_lines_at(&config, &clock, || {
        for _ in 0..50 {
            tracing::error!(event_name = "storm.a", "repetido");
        }
        clock.advance(PAST_THE_WINDOW);
        tracing::info!(event_name = "otro.punto", "distinto");
    });
    let events = events_of(&lines);
    assert_eq!(named(&events, "storm.a").len(), 5);
    assert_eq!(named(&events, "log.suppressed")[0]["suppressed"], 45);
}

/// Si no llega ningún otro evento, se notifica al cerrar el registro.
#[test]
fn discarded_events_are_reported_on_close_when_nothing_else_is_emitted() {
    let config = burst_of_five();
    let ((), lines) = capture_lines(&config, || {
        for _ in 0..50 {
            tracing::error!(event_name = "storm.b", "repetido");
        }
    });
    let events = events_of(&lines);
    assert_eq!(named(&events, "storm.b").len(), 5);
    let notice = named(&events, "log.suppressed");
    assert_eq!(notice.len(), 1, "{events:?}");
    assert_eq!(notice[0]["suppressed"], 45);
    assert_eq!(notice[0]["level"], "WARN");
}
