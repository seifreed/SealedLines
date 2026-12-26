//! Capa de diagnóstico: límite de ráfaga por punto de emisión y aviso de lo descartado.
//!
//! La ventana del límite se mide con el reloj que recibe la capa: las pruebas que la
//! cruzan adelantan el suyo y no esperan.

use std::time::Duration;

use sealedlines_diagnostics::testing::{
    TestClock, capture_lines, capture_lines_at, health, idle_guard, named,
};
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

/// La ventana dura un segundo exacto: al cumplirse, lo descartado se anuncia
/// y el punto de emisión vuelve a admitir eventos. No hace falta pasarse.
#[test]
fn window_closes_at_exactly_one_second() {
    let config = burst_of_five();
    let clock = TestClock::default();
    let ((), lines) = capture_lines_at(&config, &clock, || {
        let emit = || tracing::warn!(event_name = "storm.exact", "repetido");
        for _ in 0..7 {
            emit();
        }
        clock.advance(Duration::from_millis(999));
        emit();
        clock.advance(Duration::from_millis(1));
        emit();
    });
    let events = events_of(&lines);
    let names: Vec<_> = events.iter().map(|event| &event["event_name"]).collect();
    let mut expected = vec!["storm.exact"; 5];
    expected.extend(["log.suppressed", "storm.exact"]);
    assert_eq!(names, expected, "{events:?}");
    // Dos de la ráfaga y el que llegó un milisegundo antes de cerrarse.
    assert_eq!(named(&events, "log.suppressed")[0]["suppressed"], 3);
}

/// El límite vale para cada ventana, no solo para la primera: pasadas
/// varias, una ráfaga nueva dentro de una misma ventana se limita igual.
#[test]
fn burst_in_a_later_window_is_limited_like_the_first() {
    let config = burst_of_five();
    let clock = TestClock::default();
    let ((), lines) = capture_lines_at(&config, &clock, || {
        let emit = || tracing::warn!(event_name = "storm.later", "repetido");
        emit();
        clock.advance(PAST_THE_WINDOW);
        emit();
        clock.advance(PAST_THE_WINDOW);
        for _ in 0..50 {
            emit();
        }
    });
    let events = events_of(&lines);
    assert_eq!(
        named(&events, "storm.later").len(),
        7,
        "uno por cada ventana anterior y cinco de la ráfaga"
    );
    let notice = named(&events, "log.suppressed");
    assert_eq!(notice.len(), 1);
    assert_eq!(notice[0]["suppressed"], 45);
}

/// La ventana de un punto de emisión dura un segundo desde su primer
/// evento: la recogida de las ventanas vencidas no cierra la que aún no ha
/// durado tanto.
#[test]
fn window_that_has_not_lasted_a_second_is_not_closed_early() {
    let config = burst_of_five();
    let clock = TestClock::default();
    let ((), lines) = capture_lines_at(&config, &clock, || {
        let emit = || tracing::warn!(event_name = "storm.young", "repetido");
        clock.advance(Duration::from_millis(900));
        for _ in 0..5 {
            emit();
        }
        // Ha pasado más de un segundo desde que se instaló el registro,
        // pero solo dos décimas desde el primer evento de este punto.
        clock.advance(Duration::from_millis(200));
        for _ in 0..5 {
            emit();
        }
    });
    let events = events_of(&lines);
    assert_eq!(named(&events, "storm.young").len(), 5);
    assert_eq!(named(&events, "log.suppressed")[0]["suppressed"], 5);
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
    let notice = named(&events, "log.suppressed");
    assert_eq!(notice.len(), 1);
    assert_eq!(notice[0]["suppressed"], 45);
    // Lo recoge el otro punto de emisión, antes de su propio evento, y no el
    // cierre del registro, que lo dejaría al final.
    let names: Vec<_> = events
        .iter()
        .filter_map(|event| event["event_name"].as_str())
        .filter(|name| *name != "storm.a")
        .collect();
    assert_eq!(names, ["log.suppressed", "otro.punto"]);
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
    assert_eq!(notice[0]["component"], "diagnostics");
    assert_eq!(
        notice[0]["message"],
        "Eventos repetidos descartados por el límite de ráfaga"
    );
}

/// Un solo evento descartado también se dice, lo recoja otro punto de
/// emisión pasada la ventana o el cierre del registro.
#[test]
fn a_single_discarded_event_is_reported_too() {
    let config = burst_of_five();
    for another_event in [true, false] {
        let clock = TestClock::default();
        let ((), lines) = capture_lines_at(&config, &clock, || {
            for _ in 0..6 {
                tracing::error!(event_name = "storm.one", "repetido");
            }
            if another_event {
                clock.advance(PAST_THE_WINDOW);
                tracing::info!(event_name = "otro.punto", "distinto");
            }
        });
        let events = events_of(&lines);
        assert_eq!(named(&events, "storm.one").len(), 5);
        let notice = named(&events, "log.suppressed");
        assert_eq!(notice.len(), 1, "{another_event}");
        assert_eq!(notice[0]["suppressed"], 1);
    }
}

/// Un límite de cero no tendría sentido: se admite al menos un evento por
/// punto de emisión y ventana, y solo uno.
#[test]
fn burst_limit_of_zero_still_admits_one_event() {
    let config = Config {
        burst: 0,
        ..burst_of_five()
    };
    let ((), lines) = capture_lines(&config, || {
        for _ in 0..3 {
            tracing::error!(event_name = "storm.zero", "repetido");
        }
    });
    let events = events_of(&lines);
    assert_eq!(named(&events, "storm.zero").len(), 1);
    assert_eq!(named(&events, "log.suppressed")[0]["suppressed"], 2);
}

/// Los contadores de lo perdido no son solo para las pruebas. Al cerrar, un
/// registro que perdió eventos lo deja dicho una vez, con cuántos, para quien
/// lo lea después.
#[test]
fn log_closing_an_incomplete_registry_says_what_was_lost() {
    let config = burst_of_five();
    capture_lines(&config, || {
        for _ in 0..8 {
            tracing::info!(event_name = "burst.closing", "Evento ficticio repetido");
        }
    });
    let lost = health();
    assert!(!lost.is_complete());
    let ((), lines) = capture_lines(&config, || drop(idle_guard()));
    let events = events_of(&lines);
    let incomplete = named(&events, "log.incomplete");
    assert_eq!(incomplete.len(), 1);
    assert_eq!(incomplete[0]["level"], "WARN");
    assert_eq!(incomplete[0]["component"], "diagnostics");
    assert!(incomplete[0]["suppressed"].as_u64().is_some_and(|n| n >= 3));
    assert!(incomplete[0]["write_failures"].is_u64());
    assert!(incomplete[0]["dropped_lines"].is_u64());
}
