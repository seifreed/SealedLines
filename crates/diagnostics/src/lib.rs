//! Destino de los registros de diagnóstico de SealedLines.
//!
//! El núcleo y el adaptador emiten eventos con la fachada `tracing`; este
//! crate decide qué se conserva, con qué forma y dónde se escribe. Por diseño
//! solo salen metadatos técnicos: nunca cuerpos, alias, rutas ni secretos.
//! Consulta `docs/OBSERVABILIDAD.md`.

mod config;
mod layer;
mod sanitize;
#[cfg(feature = "testing")]
pub mod testing;

use std::io::{self, Write};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};

pub use config::{Config, Format};
pub use layer::{DiagnosticsLayer, Sink};
pub use sanitize::{SAFE_FIELDS, sanitize_text};
use tracing_appender::non_blocking::{ErrorCounter, NonBlockingBuilder, WorkerGuard};
use tracing_appender::rolling::{Builder, Rotation};
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;

/// Nombre fijo del servicio en todos los eventos.
pub const SERVICE: &str = "sealedlines";
/// Líneas en memoria antes de descartar: el registro nunca bloquea la aplicación.
const BUFFERED_LINES: usize = 4096;

static WRITE_FAILURES: AtomicU64 = AtomicU64::new(0);
static SUPPRESSED: AtomicU64 = AtomicU64::new(0);
static FILE_ERRORS: OnceLock<ErrorCounter> = OnceLock::new();

/// Indicadores de salud del propio registro.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Health {
    /// Escrituras que el destino rechazó.
    pub write_failures: u64,
    /// Eventos descartados por el límite de ráfaga.
    pub suppressed: u64,
    /// Líneas que el archivo no llegó a recibir porque el búfer estaba lleno.
    pub dropped_lines: u64,
}

pub fn health() -> Health {
    Health {
        write_failures: WRITE_FAILURES.load(Ordering::Relaxed),
        suppressed: SUPPRESSED.load(Ordering::Relaxed),
        dropped_lines: FILE_ERRORS
            .get()
            .map_or(0, |counter| counter.dropped_lines() as u64),
    }
}

/// Mantiene vivo el escritor en segundo plano; al soltarlo se vacía el búfer.
#[must_use = "al soltar el guardián se vacía y se cierra el registro"]
pub struct Guard {
    _worker: Option<WorkerGuard>,
}

/// Identificador aleatorio de una operación. No deriva de datos del usuario.
pub fn new_correlation_id() -> String {
    uuid::Uuid::new_v4().simple().to_string()
}

fn stderr_sink(format: Format) -> Sink {
    Sink::new(format, |line| io::stderr().lock().write_all(line))
}

fn file_sink(directory: &Path, max_files: usize) -> io::Result<(Sink, WorkerGuard)> {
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
        std::fs::set_permissions(directory, std::fs::Permissions::from_mode(0o700))?;
    }
    let appender = Builder::new()
        .rotation(Rotation::DAILY)
        .filename_prefix(SERVICE)
        .filename_suffix("jsonl")
        .max_log_files(max_files)
        .build(directory)
        .map_err(io::Error::other)?;
    let (writer, worker) = NonBlockingBuilder::default()
        .lossy(true)
        .buffered_lines_limit(BUFFERED_LINES)
        .finish(appender);
    let _ = FILE_ERRORS.set(writer.error_counter());
    let sink = Sink::new(Format::Json, move |line| writer.clone().write_all(line));
    Ok((sink, worker))
}

/// Instala el registro global del proceso. Nunca falla: si el archivo no puede
/// abrirse se continúa solo con stderr y se deja constancia.
pub fn init(config: &Config) -> Guard {
    let mut sinks = vec![stderr_sink(config.format)];
    let mut worker = None;
    let mut file_error = None;
    if let Some(directory) = &config.directory {
        match file_sink(directory, config.max_files) {
            Ok((sink, guard)) => {
                sinks.push(sink);
                worker = Some(guard);
            }
            Err(error) => file_error = Some(error.kind()),
        }
    }
    let layer = DiagnosticsLayer::new(sinks, config);
    let installed = tracing_subscriber::registry()
        .with(config.level)
        .with(layer)
        .try_init()
        .is_ok();
    if installed {
        tracing::info!(
            event_name = "log.initialized",
            file = worker.is_some(),
            "Registro de diagnóstico iniciado"
        );
        for key in &config.invalid {
            tracing::warn!(
                event_name = "config.invalid",
                key = *key,
                "Valor de configuración no válido; se usa el predeterminado"
            );
        }
        if let Some(kind) = file_error {
            tracing::warn!(
                event_name = "log.file_unavailable",
                error_type = ?kind,
                "No se pudo abrir el registro en archivo; se continúa con stderr"
            );
        }
    }
    Guard { _worker: worker }
}

/// Registra los fallos no controlados con su ubicación en el código, sin el
/// mensaje del pánico: ese texto puede arrastrar datos del usuario.
pub fn install_panic_hook() {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let location = info.location().map(|location| {
            let file = location.file().rsplit(['/', '\\']).next().unwrap_or("");
            format!("{file}:{}", location.line())
        });
        tracing::error!(
            event_name = "process.panic",
            location = location.as_deref().unwrap_or("desconocida"),
            "Fallo no controlado"
        );
        if cfg!(debug_assertions) {
            previous(info);
        }
    }));
}

pub(crate) fn count_write_failure() {
    WRITE_FAILURES.fetch_add(1, Ordering::Relaxed);
}

pub(crate) fn count_suppressed(events: u64) {
    SUPPRESSED.fetch_add(events, Ordering::Relaxed);
}

pub(crate) type WriteFn = Arc<dyn Fn(&[u8]) -> io::Result<()> + Send + Sync>;

#[cfg(all(test, unix))]
mod tests {
    use std::os::unix::fs::PermissionsExt;

    use super::file_sink;

    fn mode(path: &std::path::Path) -> u32 {
        std::fs::metadata(path).unwrap().permissions().mode() & 0o777
    }

    #[test]
    fn el_directorio_nuevo_es_privado_y_el_existente_no_se_toca() {
        let root = tempfile::tempdir().unwrap();
        let created = root.path().join("nuevo");
        let _sink = file_sink(&created, 2).unwrap();
        assert_eq!(mode(&created), 0o700);

        let existing = root.path().join("existente");
        std::fs::create_dir(&existing).unwrap();
        std::fs::set_permissions(&existing, std::fs::Permissions::from_mode(0o755)).unwrap();
        let _sink = file_sink(&existing, 2).unwrap();
        assert_eq!(mode(&existing), 0o755, "no se cambian permisos ajenos");

        assert!(file_sink(std::path::Path::new("relativo"), 2).is_err());
    }
}
