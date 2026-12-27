//! Captura de eventos para pruebas: sin estado global, válida en paralelo.

use std::sync::{Arc, Mutex};

use serde_json::Value;
use tracing::level_filters::LevelFilter;
use tracing_subscriber::layer::SubscriberExt;

use crate::{Config, DiagnosticsLayer, Format, Monitor, Sink};

/// Reloj de las pruebas: marca siempre la misma hora hasta que la prueba lo
/// adelanta. Sus copias comparten la hora.
#[derive(Clone)]
pub struct TestClock {
    origin: std::time::Instant,
    elapsed: Arc<Mutex<std::time::Duration>>,
}
impl Default for TestClock {
    fn default() -> Self {
        Self {
            origin: std::time::Instant::now(),
            elapsed: Arc::default(),
        }
    }
}
impl TestClock {
    /// Pasa el tiempo sin esperar.
    pub fn advance(&self, time: std::time::Duration) {
        *self.elapsed.lock().unwrap_or_else(|e| e.into_inner()) += time;
    }
    /// La hora que marca.
    fn now(&self) -> std::time::Instant {
        self.origin + *self.elapsed.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// Ejecuta `run` con un registro propio del hilo y devuelve las líneas crudas.
pub fn capture_lines<T>(config: &Config, run: impl FnOnce() -> T) -> (T, String) {
    capture_lines_at(config, &TestClock::default(), run)
}

/// Como [`capture_lines`], con el reloj `clock`, que la prueba mueve desde
/// dentro de `run`.
pub fn capture_lines_at<T>(
    config: &Config,
    clock: &TestClock,
    run: impl FnOnce() -> T,
) -> (T, String) {
    capture_monitored(config, clock, |_| run())
}

/// Como [`capture_lines_at`]; `run` recibe además la cuenta de lo que pierde
/// el registro de esta captura, que es solo suya.
pub fn capture_monitored<T>(
    config: &Config,
    clock: &TestClock,
    run: impl FnOnce(&Monitor) -> T,
) -> (T, String) {
    // Con un único registro vivo, `tracing` decide si un punto de emisión
    // interesa según el hilo que lo estrena, y otra prueba sin captura podía
    // dejarlo desactivado. Un segundo registro permanente evita ese atajo.
    static ANCHOR: std::sync::OnceLock<tracing::Dispatch> = std::sync::OnceLock::new();
    ANCHOR.get_or_init(|| tracing::Dispatch::new(tracing::subscriber::NoSubscriber::default()));
    let buffer = Arc::new(Mutex::new(Vec::new()));
    let target = buffer.clone();
    // El destino vive mientras viva el registro: cuando se suelta, este
    // extremo del canal se cierra y ya no puede llegar ninguna línea más.
    let (open, closed) = std::sync::mpsc::channel::<()>();
    let sink = Sink::new(config.format, move |line| {
        let _alive = &open;
        target
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .extend_from_slice(line);
        Ok(())
    });
    let layer = DiagnosticsLayer::with_clock(vec![sink], config, {
        let clock = clock.clone();
        Arc::new(move || clock.now())
    });
    let monitor = layer.monitor();
    let subscriber = tracing_subscriber::registry()
        .with(config.level)
        .with(layer);
    let result = tracing::subscriber::with_default(subscriber, || run(&monitor));
    // El registro escribe al cerrarse lo que aún tuviera descartado, y
    // `tracing` puede retenerlo un instante en otro hilo, mientras revisa qué
    // puntos de emisión interesan: sin esperar a que se suelte, esa última
    // línea llegaría a veces después de leer.
    let _ = closed.recv();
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

/// Campos que pueden salir en un evento sin redactar.
pub const SAFE_FIELDS: &[&str] = crate::sanitize::SAFE_FIELDS;

pub use crate::Health;

/// Guardián del registro que cuenta en `monitor`, sin escritor en segundo
/// plano: soltarlo cierra el registro como al terminar la aplicación, sin
/// instalar nada en el proceso.
pub fn idle_guard(monitor: &Monitor) -> crate::Guard {
    crate::Guard {
        _worker: None,
        monitor: monitor.clone(),
    }
}

/// El escritor en segundo plano del registro en archivo, sobre `file` en
/// lugar del archivo diario, y las líneas que guarda en memoria antes de
/// descartar. Lo que descarta se anota en `monitor`. El guardián lo cierra
/// al soltarlo.
pub fn file_writer<W: std::io::Write + Send + 'static>(
    file: W,
    monitor: &Monitor,
) -> (impl std::io::Write + Send + use<W>, crate::Guard, usize) {
    let (writer, worker) = crate::background_writer(file, monitor);
    let guard = crate::Guard {
        _worker: Some(worker),
        monitor: monitor.clone(),
    };
    (writer, guard, crate::BUFFERED_LINES)
}

/// El tope del archivo diario, sobre `file` en lugar de ese archivo: admite
/// `limit` bytes al día, de los que hoy ya tiene `written`, y el día es el
/// que diga `today`. Lo que no admite se anota en `monitor`.
pub fn capped_file(
    file: impl std::io::Write + Send,
    limit: u64,
    written: u64,
    today: impl Fn() -> i32 + Send + 'static,
    monitor: &Monitor,
) -> impl std::io::Write + Send {
    crate::cap::DailyCap::new(file, limit, written, Box::new(today), monitor.clone())
}

/// El tope del archivo diario de `directory`, sobre `file` en lugar de ese
/// archivo: cuenta lo que el archivo de hoy ya ocupe en la carpeta, como al
/// arrancar el registro. Lo que no admite se anota en `monitor`.
pub fn capped_daily_file(
    file: impl std::io::Write + Send,
    directory: &std::path::Path,
    limit: u64,
    monitor: &Monitor,
) -> impl std::io::Write + Send {
    crate::cap::DailyCap::over_directory(file, directory, limit, monitor.clone())
}

/// Identificador aleatorio de una operación. No deriva de datos del usuario.
pub fn new_correlation_id() -> String {
    uuid::Uuid::new_v4().simple().to_string()
}

/// [`Config::from_env`] con una fuente inyectable en lugar del entorno.
pub fn config_from(lookup: impl Fn(&str) -> Option<String>) -> Config {
    Config::from_lookup(lookup)
}
