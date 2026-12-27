//! Capa de diagnóstico: límite de ráfaga por punto de emisión y aviso de lo descartado.
//!
//! La ventana del límite se mide con el reloj que recibe la capa: las pruebas que la
//! cruzan adelantan el suyo y no esperan. Cada captura es un registro con su propia
//! cuenta de lo perdido, así que las cifras son exactas aunque las pruebas corran a la vez.

use std::io::{self, Write};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use sealedlines_diagnostics::testing::{
    Health, TestClock, capped_file, capture_lines, capture_lines_at, capture_monitored,
    file_writer, idle_guard, named,
};
use sealedlines_diagnostics::{Config, DiagnosticsLayer, Format, Sink};
use serde_json::Value;
use tracing::level_filters::LevelFilter;
use tracing_subscriber::layer::SubscriberExt;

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
    let clock = TestClock::default();
    let (suppressed, lines) = capture_monitored(&config, &clock, |monitor| {
        // El límite es por punto de emisión: todos los eventos salen del mismo.
        let emit = || tracing::warn!(event_name = "storm", "repetido");
        for _ in 0..500 {
            emit();
        }
        assert_eq!(monitor.health().suppressed, 495, "se cuenta al descartar");
        clock.advance(PAST_THE_WINDOW);
        emit();
        monitor.health().suppressed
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
    assert_eq!(suppressed, 495);
}

/// La ventana es deslizante: en ningún segundo, empiece cuando empiece, pasan
/// más eventos de un punto que su límite. Una ventana que se reiniciara con
/// el primer evento dejaría pasar aquí nueve en una décima de segundo: cuatro
/// al final de una y cinco al principio de la siguiente.
#[test]
fn no_second_admits_more_than_the_burst_wherever_it_starts() {
    let config = burst_of_five();
    let clock = TestClock::default();
    let admitted = |lines: &str| named(&events_of(lines), "storm.edge").len();
    let (suppressed, lines) = capture_monitored(&config, &clock, |monitor| {
        let emit = |times: usize| {
            for _ in 0..times {
                tracing::warn!(event_name = "storm.edge", "repetido");
            }
        };
        emit(1);
        clock.advance(Duration::from_millis(950));
        emit(4);
        // Un segundo después del primero solo ha caducado ese: cabe uno más.
        clock.advance(Duration::from_millis(50));
        emit(5);
        let at_the_edge = monitor.health().suppressed;
        // Hasta que no caducan los cuatro del final no cabe ninguno más.
        clock.advance(Duration::from_millis(949));
        emit(1);
        clock.advance(Duration::from_millis(1));
        emit(5);
        (at_the_edge, monitor.health().suppressed)
    });
    // Uno, cuatro, uno, ninguno y cuatro.
    assert_eq!(admitted(&lines), 10);
    assert_eq!(suppressed, (4, 6));
}

/// El cierre de una operación pasa por el mismo límite que un evento: una
/// ráfaga de operaciones del mismo punto deja las que caben, y las demás se
/// cuentan y se anuncian.
#[test]
fn burst_of_closed_operations_is_limited_and_announced_like_any_event() {
    let config = burst_of_five();
    let clock = TestClock::default();
    let (suppressed, lines) = capture_monitored(&config, &clock, |monitor| {
        for _ in 0..500 {
            let operation = tracing::info_span!("operation", operation = "storm.operation");
            drop(operation);
        }
        monitor.health().suppressed
    });
    let events = events_of(&lines);
    assert_eq!(named(&events, "operation.completed").len(), 5);
    let notice = named(&events, "log.suppressed");
    assert_eq!(notice.len(), 1);
    assert_eq!(notice[0]["suppressed"], 495);
    assert_eq!(suppressed, 495);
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

/// Archivo que no termina de escribir hasta que la prueba lo suelta, y que
/// avisa cuando recibe la primera línea.
struct Stalled {
    started: Sender<()>,
    release: Receiver<()>,
}
impl Write for Stalled {
    fn write(&mut self, line: &[u8]) -> io::Result<usize> {
        let _ = self.started.send(());
        let _ = self.release.recv();
        Ok(line.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// Los contadores de lo perdido no son solo para las pruebas. Al cerrar, un
/// registro que perdió eventos lo deja dicho una vez, para quien lo lea
/// después, con cada pérdida bajo su nombre: aquí las cuatro son distintas.
#[test]
fn log_closing_an_incomplete_registry_says_each_loss_with_its_own_count() {
    let kept = Arc::new(Mutex::new(Vec::new()));
    let lines = kept.clone();
    let whole = Sink::new(Format::Json, move |line| {
        lines.lock().unwrap().extend_from_slice(line);
        Ok(())
    });
    let broken = Sink::new(Format::Json, |_| Err(io::Error::other("destino roto")));
    let layer = DiagnosticsLayer::new(vec![whole, broken], &burst_of_five());
    let monitor = layer.monitor();
    let subscriber = tracing_subscriber::registry().with(layer);
    let lost = tracing::subscriber::with_default(subscriber, || {
        // Cinco escrituras que el destino roto rechaza y un evento de más.
        for _ in 0..6 {
            tracing::info!(event_name = "burst.closing", "Evento ficticio repetido");
        }
        // Dos líneas que no caben en un archivo diario ya lleno.
        let mut full = capped_file(io::sink(), 0, 0, || 0, &monitor);
        for _ in 0..2 {
            full.write_all(b"linea\n").unwrap();
        }
        // Tres líneas sin sitio en el búfer de un archivo detenido.
        let (started, first_line) = channel();
        let (release, stalled) = channel();
        let file = Stalled {
            started,
            release: stalled,
        };
        let (mut writer, guard, buffered) = file_writer(file, &monitor);
        writer.write_all(b"primera\n").unwrap();
        first_line.recv().unwrap();
        for _ in 0..buffered + 3 {
            let _ = writer.write_all(b"linea\n");
        }
        let lost = guard.health();
        drop(release);
        drop(guard);
        lost
    });
    assert_eq!(
        lost,
        Health {
            write_failures: 5,
            suppressed: 1,
            dropped_lines: 3,
            capped_lines: 2,
        }
    );
    let lines = String::from_utf8(kept.lock().unwrap().clone()).unwrap();
    let events = events_of(&lines);
    let incomplete = named(&events, "log.incomplete");
    assert_eq!(incomplete.len(), 1);
    assert_eq!(incomplete[0]["level"], "WARN");
    assert_eq!(incomplete[0]["component"], "diagnostics");
    assert_eq!(incomplete[0]["write_failures"], 5);
    assert_eq!(incomplete[0]["suppressed"], 1);
    assert_eq!(incomplete[0]["dropped_lines"], 3);
    assert_eq!(incomplete[0]["capped_lines"], 2);
}

/// Un registro que no ha perdido nada se cierra sin decir nada.
#[test]
fn log_closing_a_complete_registry_adds_nothing() {
    let config = burst_of_five();
    let ((), lines) = capture_monitored(&config, &TestClock::default(), |monitor| {
        tracing::info!(event_name = "burst.whole", "Evento ficticio");
        drop(idle_guard(monitor));
    });
    let events = events_of(&lines);
    assert_eq!(events.len(), 1, "{events:?}");
    assert!(named(&events, "log.incomplete").is_empty());
}

/// Lo que no es una operación se cierra sin dejar nada y sin gastar el
/// límite de nadie: ni cuenta como evento ni puede hacer que se descarte uno.
#[test]
fn closing_what_is_not_an_operation_counts_for_no_burst() {
    let config = burst_of_five();
    let (health, lines) = capture_monitored(&config, &TestClock::default(), |monitor| {
        for _ in 0..50 {
            drop(tracing::info_span!("paso", count = 1));
        }
        monitor.health()
    });
    assert!(health.is_complete(), "{health:?}");
    assert_eq!(lines, "");
}

/// Lo descartado se anuncia cuando la ráfaga de su punto ha pasado, no
/// antes: mientras ese punto siga sin sitio, sus descartes se siguen
/// sumando y salen juntos en un solo aviso.
#[test]
fn discarded_events_of_a_burst_still_going_are_announced_once_it_is_over() {
    let config = burst_of_five();
    let clock = TestClock::default();
    let ((), lines) = capture_lines_at(&config, &clock, || {
        let emit = || tracing::warn!(event_name = "storm.going", "repetido");
        clock.advance(Duration::from_millis(900));
        for _ in 0..7 {
            emit();
        }
        // Ya ha pasado un segundo desde que se instaló el registro, y aquí
        // se recogen los avisos pendientes: la ráfaga de este punto sigue.
        clock.advance(Duration::from_millis(200));
        emit();
    });
    let events = events_of(&lines);
    let notices = named(&events, "log.suppressed");
    assert_eq!(notices.len(), 1, "{events:?}");
    assert_eq!(notices[0]["suppressed"], 3);
    assert_eq!(events.last().unwrap()["event_name"], "log.suppressed");
}

/// Los avisos pendientes se recogen como mucho una vez por segundo: el que
/// madura entre dos recogidas espera a la siguiente.
#[test]
fn pending_notices_are_collected_at_most_once_a_second() {
    let config = burst_of_five();
    let clock = TestClock::default();
    let ((), lines) = capture_lines_at(&config, &clock, || {
        let other = || tracing::info!(event_name = "otro.punto", "distinto");
        clock.advance(Duration::from_millis(1000));
        other();
        clock.advance(Duration::from_millis(100));
        for _ in 0..6 {
            tracing::warn!(event_name = "storm.late", "repetido");
        }
        // Un segundo después de la primera recogida: la ráfaga aún no ha
        // pasado.
        clock.advance(Duration::from_millis(900));
        other();
        // La ráfaga ya pasó, pero no toca recoger hasta el segundo siguiente.
        clock.advance(Duration::from_millis(100));
        other();
        clock.advance(Duration::from_millis(900));
        other();
    });
    let events = events_of(&lines);
    let names: Vec<_> = events
        .iter()
        .filter_map(|event| event["event_name"].as_str())
        .filter(|name| *name != "storm.late")
        .collect();
    assert_eq!(
        names,
        [
            "otro.punto",
            "otro.punto",
            "otro.punto",
            "log.suppressed",
            "otro.punto"
        ]
    );
    assert_eq!(named(&events, "log.suppressed")[0]["suppressed"], 1);
}
