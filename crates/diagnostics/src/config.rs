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
    pub level: LevelFilter,
    pub format: Format,
    /// Directorio del registro en archivo; `None` (predeterminado) lo desactiva.
    pub directory: Option<PathBuf>,
    /// Archivos diarios que se conservan.
    pub max_files: usize,
    /// Eventos por segundo admitidos desde un mismo punto del código.
    pub burst: u32,
    pub environment: &'static str,
    /// Variables con un valor que no se pudo interpretar.
    pub invalid: Vec<&'static str>,
}

pub const ENV_LEVEL: &str = "SEALEDLINES_LOG_LEVEL";
pub const ENV_FORMAT: &str = "SEALEDLINES_LOG_FORMAT";
pub const ENV_DIRECTORY: &str = "SEALEDLINES_LOG_DIR";
pub const ENV_FILES: &str = "SEALEDLINES_LOG_FILES";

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
            max_files: 7,
            burst: 20,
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
            match value.trim().to_ascii_lowercase().as_str() {
                "off" => config.level = LevelFilter::OFF,
                "error" => config.level = LevelFilter::ERROR,
                "warn" => config.level = LevelFilter::WARN,
                "info" => config.level = LevelFilter::INFO,
                "debug" => config.level = LevelFilter::DEBUG,
                "trace" => config.level = LevelFilter::TRACE,
                _ => config.invalid.push(ENV_LEVEL),
            }
        }
        if let Some(value) = read(ENV_FORMAT) {
            match value.trim().to_ascii_lowercase().as_str() {
                "json" => config.format = Format::Json,
                "text" => config.format = Format::Text,
                _ => config.invalid.push(ENV_FORMAT),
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
            match value.trim().parse::<usize>() {
                Ok(files) if (1..=30).contains(&files) => config.max_files = files,
                _ => config.invalid.push(ENV_FILES),
            }
        }
        config
    }
}
