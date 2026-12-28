//! Destino de los registros de diagnóstico de SealedLines.
//!
//! El núcleo y el adaptador emiten eventos con la fachada `tracing`; este
//! crate decide qué se conserva, con qué forma y dónde se escribe. Por diseño
//! solo salen metadatos técnicos: nunca cuerpos, alias, rutas ni secretos.
//! Consulta `docs/OBSERVABILIDAD.md`.

mod cap;
mod config;
mod layer;
mod sanitize;
#[cfg(feature = "testing")]
pub mod testing;

use std::io::{self, Write};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::Instant;

pub use config::{Config, Format};
pub use layer::{Clock, DiagnosticsLayer, Sink};
use tracing_appender::non_blocking::{ErrorCounter, NonBlocking, NonBlockingBuilder, WorkerGuard};
use tracing_appender::rolling::{Builder, Rotation};
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;

/// Destino de los eventos del propio registro: el campo `component` sale de
/// su último tramo y no depende del archivo que emite.
pub(crate) const LOG_TARGET: &str = concat!(module_path!(), "::diagnostics");
/// Nombre fijo del servicio en todos los eventos.
const SERVICE: &str = "sealedlines";
/// Líneas en memoria antes de descartar: el registro nunca bloquea la aplicación.
const BUFFERED_LINES: usize = 4096;
/// Permisos del directorio de registro que crea la aplicación: solo su dueño.
#[cfg(unix)]
const PRIVATE_DIRECTORY_MODE: u32 = 0o700;

/// Lo que un registro ha perdido desde que se creó.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Health {
    /// Escrituras que el destino rechazó.
    pub write_failures: u64,
    /// Eventos descartados por el límite de ráfaga.
    pub suppressed: u64,
    /// Líneas que el archivo no llegó a recibir porque el búfer estaba lleno.
    pub dropped_lines: u64,
    /// Líneas que no se escribieron en el archivo diario porque ya había
    /// alcanzado su tamaño máximo.
    pub capped_lines: u64,
}
impl Health {
    /// No se ha perdido nada.
    pub fn is_complete(&self) -> bool {
        self.write_failures == 0
            && self.suppressed == 0
            && self.dropped_lines == 0
            && self.capped_lines == 0
    }
}

/// Contadores de lo que pierde un registro.
#[derive(Default)]
struct Counters {
    /// Escrituras que algún destino rechazó.
    write_failures: AtomicU64,
    /// Eventos descartados por el límite de ráfaga.
    suppressed: AtomicU64,
    /// Líneas que el archivo diario no admitió por su tamaño máximo.
    capped_lines: AtomicU64,
    /// Contador de líneas que el archivo no llegó a recibir, si lo hay.
    file_errors: OnceLock<ErrorCounter>,
}

/// Cuenta de lo que un registro lleva perdido. Cada registro tiene la suya:
/// dos que convivan en un proceso, como los de dos pruebas, no se mezclan.
/// Sus copias leen la misma cuenta.
#[derive(Clone, Default)]
pub struct Monitor(Arc<Counters>);
impl Monitor {
    /// Lo perdido hasta ahora.
    pub fn health(&self) -> Health {
        let read = |counter: &AtomicU64| counter.load(Ordering::Relaxed);
        Health {
            write_failures: read(&self.0.write_failures),
            suppressed: read(&self.0.suppressed),
            dropped_lines: self.0.file_errors.get().map_or(0, |counter| {
                u64::try_from(counter.dropped_lines()).unwrap_or(u64::MAX)
            }),
            capped_lines: read(&self.0.capped_lines),
        }
    }
    pub(crate) fn count_write_failure(&self) {
        self.0.write_failures.fetch_add(1, Ordering::Relaxed);
    }
    pub(crate) fn count_suppressed(&self) {
        self.0.suppressed.fetch_add(1, Ordering::Relaxed);
    }
    pub(crate) fn count_capped_line(&self) {
        self.0.capped_lines.fetch_add(1, Ordering::Relaxed);
    }
}

/// Mantiene vivo el escritor en segundo plano; al soltarlo se vacía el búfer.
#[must_use = "al soltar el guardián se vacía y se cierra el registro"]
pub struct Guard {
    _worker: Option<WorkerGuard>,
    /// Cuenta de lo que ha perdido el registro que guarda.
    monitor: Monitor,
}
impl Guard {
    /// Lo que el registro ha perdido desde que se instaló.
    pub fn health(&self) -> Health {
        self.monitor.health()
    }
}
impl Drop for Guard {
    /// Después de vaciar y cerrar, deja dicho si el registro está incompleto:
    /// quien lo lea después sabe que faltan eventos y cuántos. Un registro
    /// completo no añade nada.
    fn drop(&mut self) {
        drop(self._worker.take());
        let health = self.health();
        if !health.is_complete() {
            tracing::warn!(
                target: LOG_TARGET,
                event_name = "log.incomplete",
                write_failures = health.write_failures,
                suppressed = health.suppressed,
                dropped_lines = health.dropped_lines,
                capped_lines = health.capped_lines,
                "El registro de diagnóstico perdió eventos"
            );
        }
    }
}

fn stderr_sink(format: Format) -> Sink {
    // `write_all` toma el candado de stderr para la línea entera.
    Sink::new(format, |line| io::stderr().write_all(line))
}

/// Destino del archivo diario de `directory`, con su retención y su tamaño
/// máximo. Lo que el archivo no admita se anota en `monitor`.
fn file_sink(
    directory: &Path,
    config: &Config,
    monitor: &Monitor,
) -> io::Result<(Sink, WorkerGuard)> {
    if !directory.is_absolute() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "ruta no absoluta",
        ));
    }
    // Un directorio que ya existía es de la persona: no se le cambian los permisos.
    #[cfg(unix)]
    let created = !directory.is_dir();
    std::fs::create_dir_all(directory)?;
    #[cfg(unix)]
    if created {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(
            directory,
            std::fs::Permissions::from_mode(PRIVATE_DIRECTORY_MODE),
        )?;
    }
    let appender = Builder::new()
        .rotation(Rotation::DAILY)
        .filename_prefix(SERVICE)
        .filename_suffix("jsonl")
        .max_log_files(config.max_files)
        .build(directory)
        .map_err(io::Error::other)?;
    let capped =
        cap::DailyCap::over_directory(appender, directory, config.max_file_bytes, monitor.clone());
    let (writer, worker) = background_writer(capped, monitor);
    let sink = Sink::new(Format::Json, move |line| writer.clone().write_all(line));
    Ok((sink, worker))
}

/// Escritor en segundo plano del archivo: con el búfer lleno la línea se
/// descarta y se cuenta, en vez de detener a quien registra. El contador es
/// el que lee `monitor`, que solo admite un archivo: el primero.
fn background_writer(
    file: impl Write + Send + 'static,
    monitor: &Monitor,
) -> (NonBlocking, WorkerGuard) {
    let file = ObservedWriter {
        file,
        monitor: monitor.clone(),
    };
    let (writer, worker) = NonBlockingBuilder::default()
        .lossy(true)
        .buffered_lines_limit(BUFFERED_LINES)
        .finish(file);
    let _ = monitor.0.file_errors.set(writer.error_counter());
    (writer, worker)
}

/// Cuenta los fallos del escritor en segundo plano. `tracing-appender` no los
/// expone y su último `eprintln!` incluiría el texto de un error del sistema.
struct ObservedWriter<W> {
    file: W,
    monitor: Monitor,
}

impl<W: Write> Write for ObservedWriter<W> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.file
            .write(bytes)
            .inspect_err(|_| self.monitor.count_write_failure())
    }

    fn flush(&mut self) -> io::Result<()> {
        if self.file.flush().is_err() {
            self.monitor.count_write_failure();
        }
        // El trabajador externo imprime el error de flush a stderr. Ya está
        // contado; no se filtra su texto ni se detiene el cierre.
        Ok(())
    }
}

/// Instala el registro global del proceso. Nunca falla: si el archivo no puede
/// abrirse se continúa solo con stderr y se deja constancia.
pub fn init(config: &Config) -> Guard {
    let mut sinks = vec![stderr_sink(config.format)];
    let mut worker = None;
    let mut file_error = None;
    let monitor = Monitor::default();
    if let Some(directory) = &config.directory {
        match file_sink(directory, config, &monitor) {
            Ok((sink, guard)) => {
                sinks.push(sink);
                worker = Some(guard);
            }
            Err(error) => file_error = Some(error.kind()),
        }
    }
    let layer = DiagnosticsLayer::monitored(sinks, config, Arc::new(Instant::now), monitor.clone());
    let installed = tracing_subscriber::registry()
        .with(config.level)
        .with(layer)
        .try_init()
        .is_ok();
    if installed {
        tracing::info!(
            target: LOG_TARGET,
            event_name = "log.initialized",
            file = worker.is_some(),
            "Registro de diagnóstico iniciado"
        );
        for key in &config.invalid {
            tracing::warn!(
                target: LOG_TARGET,
                event_name = "config.invalid",
                key = *key,
                "Valor de configuración no válido; se usa el predeterminado"
            );
        }
        if let Some(kind) = file_error {
            tracing::warn!(
                target: LOG_TARGET,
                event_name = "log.file_unavailable",
                error_type = ?kind,
                "No se pudo abrir el registro en archivo; se continúa con stderr"
            );
        }
    }
    Guard {
        _worker: worker,
        monitor,
    }
}

/// Registra los fallos no controlados con su ubicación en el código, sin el
/// mensaje del pánico: ese texto puede arrastrar datos del usuario.
pub fn install_panic_hook() {
    std::panic::set_hook(Box::new(|info| {
        // Sin ubicación, el evento sale sin ese campo: no se inventa una.
        let location = info
            .location()
            .map(|location| panic_site(location.file(), location.line()));
        tracing::error!(
            target: LOG_TARGET,
            event_name = "process.panic",
            location = location.as_deref(),
            "Fallo no controlado"
        );
    }));
}

/// Archivo y línea del código en que ocurrió un fallo, sin el resto de la
/// ruta: los directorios pueden llevar el nombre de quien compiló. La ruta
/// llega con los separadores del sistema en que se compiló, sea el que sea.
fn panic_site(path: &str, line: u32) -> String {
    let file = path.rsplit_once(['/', '\\']).map_or(path, |(_, file)| file);
    format!("{file}:{line}")
}

pub(crate) type WriteFn = Arc<dyn Fn(&[u8]) -> io::Result<()> + Send + Sync>;

#[cfg(all(test, unix))]
mod tests;
