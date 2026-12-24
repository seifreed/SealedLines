//! Configuración del registro leída del entorno: valores por omisión seguros,
//! valores admitidos y valores inválidos que se ignoran y se anotan.

use sealedlines_diagnostics::Format;
use sealedlines_diagnostics::testing::config_from;
use tracing::level_filters::LevelFilter;

#[test]
fn without_variables_there_is_no_file_log_and_seven_files_are_kept() {
    let default = config_from(|_| None);
    assert_eq!(
        default.directory, None,
        "sin registro en disco salvo petición expresa"
    );
    assert!(default.invalid.is_empty());
    assert_eq!(default.max_files, 7);
}

#[test]
fn valid_values_are_read_ignoring_case_and_spaces() {
    let absolute = std::env::temp_dir().join("sealedlines-logs");
    let wanted = absolute.to_string_lossy().into_owned();
    let config = config_from(|key| match key {
        "SEALEDLINES_LOG_LEVEL" => Some(" Trace ".into()),
        "SEALEDLINES_LOG_FORMAT" => Some("JSON".into()),
        "SEALEDLINES_LOG_DIR" => Some(wanted.clone()),
        "SEALEDLINES_LOG_FILES" => Some("3".into()),
        _ => None,
    });
    assert_eq!(config.level, LevelFilter::TRACE);
    assert_eq!(config.format, Format::Json);
    assert_eq!(config.directory, Some(absolute));
    assert_eq!(config.max_files, 3);
    assert!(config.invalid.is_empty());
}

#[test]
fn invalid_values_fall_back_to_defaults_and_are_noted() {
    let default = config_from(|_| None);
    let config = config_from(|key| match key {
        "SEALEDLINES_LOG_LEVEL" => Some("ruidoso".into()),
        "SEALEDLINES_LOG_FORMAT" => Some("xml".into()),
        "SEALEDLINES_LOG_DIR" => Some("relativo/logs".into()),
        "SEALEDLINES_LOG_FILES" => Some("0".into()),
        _ => None,
    });
    assert_eq!(config.level, default.level);
    assert_eq!(config.format, default.format);
    assert_eq!(config.directory, None);
    assert_eq!(config.max_files, 7);
    assert_eq!(config.invalid.len(), 4);
}

#[test]
fn level_off_is_accepted_as_a_value() {
    assert_eq!(config_from(|_| Some("off".into())).level, LevelFilter::OFF);
}
