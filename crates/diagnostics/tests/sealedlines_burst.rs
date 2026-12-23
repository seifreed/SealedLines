//! Capa de diagnóstico: límite de ráfaga por punto de emisión y aviso de lo descartado.
//!
//! La ventana del límite se mide con el reloj monótono del proceso, que la capa no deja
//! inyectar: las dos pruebas que la cruzan esperan algo más de un segundo. La espera es
//! una cota inferior, así que una máquina lenta no las hace fallar.

use std::time::Duration;

use sealedlines_diagnostics::testing::{capture_lines, health, named};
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
fn una_tormenta_de_eventos_se_limita_y_se_avisa() {
    let config = burst_of_five();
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
        std::thread::sleep(PAST_THE_WINDOW);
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
fn los_descartes_los_notifica_otro_punto_de_emision_pasada_la_ventana() {
    let config = burst_of_five();
    let ((), lines) = capture_lines(&config, || {
        for _ in 0..50 {
            tracing::error!(event_name = "storm.a", "repetido");
        }
        std::thread::sleep(PAST_THE_WINDOW);
        tracing::info!(event_name = "otro.punto", "distinto");
    });
    let events = events_of(&lines);
    assert_eq!(named(&events, "storm.a").len(), 5);
    assert_eq!(named(&events, "log.suppressed")[0]["suppressed"], 45);
}

/// Si no llega ningún otro evento, se notifica al cerrar el registro.
#[test]
fn los_descartes_se_notifican_al_cerrar_si_nadie_mas_emite() {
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
