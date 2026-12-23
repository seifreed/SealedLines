use std::path::PathBuf;

use tracing::level_filters::LevelFilter;

/// Forma de cada línea.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    /// Un objeto JSON por línea.
    Json,
    /// Texto compacto para leer en una terminal.
    Text,
}

/// Configuración del registro. Los valores predeterminados no escriben en disco.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    /// Nivel mínimo que se registra.
    pub level: LevelFilter,
    /// Formato de cada línea.
    pub format: Format,
    /// Directorio del registro en archivo; `None` (predeterminado) lo desactiva.
    pub directory: Option<PathBuf>,
    /// Archivos diarios que se conservan.
    pub max_files: usize,
    /// Eventos por segundo admitidos desde un mismo punto del código.
    pub burst: u32,
    /// Entorno que acompaña a cada evento.
    pub environment: &'static str,
    /// Variables con un valor que no se pudo interpretar.
    pub invalid: Vec<&'static str>,
}

const ENV_LEVEL: &str = "SEALEDLINES_LOG_LEVEL";
const ENV_FORMAT: &str = "SEALEDLINES_LOG_FORMAT";
const ENV_DIRECTORY: &str = "SEALEDLINES_LOG_DIR";
const ENV_FILES: &str = "SEALEDLINES_LOG_FILES";

/// Archivos diarios que se conservan si no se indica otra cosa.
const DEFAULT_MAX_FILES: usize = 7;
/// Retención máxima que admite la configuración, en archivos diarios.
const MAX_FILES_LIMIT: usize = 30;
/// Eventos por segundo que se admiten desde un mismo punto del código.
const DEFAULT_BURST: u32 = 20;

fn parse_level(value: &str) -> Option<LevelFilter> {
    match value.trim().to_ascii_lowercase().as_str() {
        "off" => Some(LevelFilter::OFF),
        "error" => Some(LevelFilter::ERROR),
        "warn" => Some(LevelFilter::WARN),
        "info" => Some(LevelFilter::INFO),
        "debug" => Some(LevelFilter::DEBUG),
        "trace" => Some(LevelFilter::TRACE),
        _ => None,
    }
}

fn parse_format(value: &str) -> Option<Format> {
    match value.trim().to_ascii_lowercase().as_str() {
        "json" => Some(Format::Json),
        "text" => Some(Format::Text),
        _ => None,
    }
}

fn parse_max_files(value: &str) -> Option<usize> {
    value
        .trim()
        .parse()
        .ok()
        .filter(|files| (1..=MAX_FILES_LIMIT).contains(files))
}

impl Default for Config {
    fn default() -> Self {
        let development = cfg!(debug_assertions);
        Self {
            level: if development {
                LevelFilter::DEBUG
            } else {
                LevelFilter::INFO
            },
            format: if development {
                Format::Text
            } else {
                Format::Json
            },
            directory: None,
            max_files: DEFAULT_MAX_FILES,
            burst: DEFAULT_BURST,
            environment: if development {
                "development"
            } else {
                "production"
            },
            invalid: Vec::new(),
        }
    }
}

impl Config {
    /// Lee la configuración del entorno del proceso.
    pub fn from_env() -> Self {
        Self::from_lookup(|key| std::env::var(key).ok())
    }

    /// Igual que [`Config::from_env`] con una fuente inyectable para pruebas.
    pub fn from_lookup(lookup: impl Fn(&str) -> Option<String>) -> Self {
        let mut config = Self::default();
        let read = |key| lookup(key).filter(|value| !value.trim().is_empty());
        if let Some(value) = read(ENV_LEVEL) {
            match parse_level(&value) {
                Some(level) => config.level = level,
                None => config.invalid.push(ENV_LEVEL),
            }
        }
        if let Some(value) = read(ENV_FORMAT) {
            match parse_format(&value) {
                Some(format) => config.format = format,
                None => config.invalid.push(ENV_FORMAT),
            }
        }
        if let Some(value) = read(ENV_DIRECTORY) {
            let path = PathBuf::from(value);
            if path.is_absolute() {
                config.directory = Some(path);
            } else {
                config.invalid.push(ENV_DIRECTORY);
            }
        }
        if let Some(value) = read(ENV_FILES) {
            match parse_max_files(&value) {
                Some(files) => config.max_files = files,
                None => config.invalid.push(ENV_FILES),
            }
        }
        config
    }
}
