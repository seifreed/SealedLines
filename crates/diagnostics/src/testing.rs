//! Captura de eventos para pruebas: sin estado global, válida en paralelo.

use std::sync::{Arc, Mutex};

use serde_json::Value;
use tracing::level_filters::LevelFilter;
use tracing_subscriber::layer::SubscriberExt;

use crate::{Config, DiagnosticsLayer, Format, Sink};

/// Ejecuta `run` con un registro propio del hilo y devuelve las líneas crudas.
pub fn capture_lines<T>(config: &Config, run: impl FnOnce() -> T) -> (T, String) {
    // Con un único registro vivo, `tracing` decide si un punto de emisión
    // interesa según el hilo que lo estrena, y otra prueba sin captura podía
    // dejarlo desactivado. Un segundo registro permanente evita ese atajo.
    static ANCHOR: std::sync::OnceLock<tracing::Dispatch> = std::sync::OnceLock::new();
    ANCHOR.get_or_init(|| tracing::Dispatch::new(tracing::subscriber::NoSubscriber::default()));
    let buffer = Arc::new(Mutex::new(Vec::new()));
    let target = buffer.clone();
    let sink = Sink::new(config.format, move |line| {
        target
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .extend_from_slice(line);
        Ok(())
    });
    let subscriber = tracing_subscriber::registry()
        .with(config.level)
        .with(DiagnosticsLayer::new(vec![sink], config));
    let result = tracing::subscriber::with_default(subscriber, run);
    let bytes = buffer.lock().unwrap_or_else(|e| e.into_inner()).clone();
    (result, String::from_utf8_lossy(&bytes).into_owned())
}

/// Como [`capture_lines`], en JSON, nivel TRACE y sin límite de ráfaga efectivo.
pub fn capture<T>(run: impl FnOnce() -> T) -> (T, Vec<Value>) {
    let config = Config {
        level: LevelFilter::TRACE,
        format: Format::Json,
        burst: u32::MAX,
        ..Config::default()
    };
    let (result, lines) = capture_lines(&config, run);
    let events = lines
        .lines()
        // Cada línea es un objeto JSON; si alguna no lo fuera, queda tal cual
        // como texto para que la aserción de la prueba la muestre.
        .map(|line| serde_json::from_str(line).unwrap_or_else(|_| Value::String(line.to_owned())))
        .collect();
    (result, events)
}

/// Eventos con ese `event_name`.
pub fn named<'a>(events: &'a [Value], name: &str) -> Vec<&'a Value> {
    events
        .iter()
        .filter(|event| event["event_name"] == name)
        .collect()
}
