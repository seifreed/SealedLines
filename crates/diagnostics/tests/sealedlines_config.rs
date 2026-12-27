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
    assert_eq!(default.burst, 20, "eventos por punto de emisión y segundo");
    assert_eq!(default.max_file_bytes, 67_108_864, "64 MiB por archivo");
}

/// Sin variables, el nivel, el formato y el entorno son los de la
/// compilación: detalle y texto en desarrollo, información y JSON en
/// producción.
#[test]
fn defaults_follow_the_build_profile() {
    let default = config_from(|_| None);
    let (level, format, environment) = if cfg!(debug_assertions) {
        (LevelFilter::DEBUG, Format::Text, "development")
    } else {
        (LevelFilter::INFO, Format::Json, "production")
    };
    assert_eq!(default.level, level);
    assert_eq!(default.format, format);
    assert_eq!(default.environment, environment);
}

#[test]
fn valid_values_are_read_ignoring_case_and_spaces() {
    let absolute = std::env::temp_dir().join("sealedlines-logs");
    let wanted = absolute.to_string_lossy().into_owned();
    let config = config_from(|key| match key {
        "SEALEDLINES_LOG_LEVEL" => Some(" Trace ".into()),
        "SEALEDLINES_LOG_FORMAT" => Some(" JSON ".into()),
        "SEALEDLINES_LOG_DIR" => Some(wanted.clone()),
        "SEALEDLINES_LOG_FILES" => Some(" 3 ".into()),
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

/// Una variable definida pero vacía, o solo con espacios, es una variable
/// sin definir: ni cambia nada ni consta como valor inválido.
#[test]
fn empty_or_blank_variable_counts_as_absent() {
    let default = config_from(|_| None);
    for written in ["", "  "] {
        let config = config_from(|_| Some(written.into()));
        assert_eq!(config.level, default.level, "{written:?}");
        assert_eq!(config.format, default.format, "{written:?}");
        assert_eq!(config.directory, None, "{written:?}");
        assert_eq!(config.max_files, default.max_files, "{written:?}");
        assert!(config.invalid.is_empty(), "{written:?}");
    }
}

#[test]
fn level_off_is_accepted_as_a_value() {
    assert_eq!(config_from(|_| Some("off".into())).level, LevelFilter::OFF);
}

/// Cada nivel y cada formato admitidos se leen como lo que son.
#[test]
fn every_level_and_format_is_read_as_itself() {
    for (written, level) in [
        ("off", LevelFilter::OFF),
        ("error", LevelFilter::ERROR),
        ("warn", LevelFilter::WARN),
        ("info", LevelFilter::INFO),
        ("debug", LevelFilter::DEBUG),
        ("trace", LevelFilter::TRACE),
    ] {
        let config = config_from(|key| (key == "SEALEDLINES_LOG_LEVEL").then(|| written.into()));
        assert_eq!(config.level, level, "{written}");
        assert!(config.invalid.is_empty(), "{written}");
    }
    for (written, format) in [("json", Format::Json), ("text", Format::Text)] {
        let config = config_from(|key| (key == "SEALEDLINES_LOG_FORMAT").then(|| written.into()));
        assert_eq!(config.format, format, "{written}");
        assert!(config.invalid.is_empty(), "{written}");
    }
}

/// La retención admite de uno a treinta archivos diarios.
#[test]
fn retention_outside_one_to_thirty_files_is_invalid() {
    let files = |written: &str| {
        let written = written.to_owned();
        config_from(move |key| (key == "SEALEDLINES_LOG_FILES").then(|| written.clone()))
    };
    assert_eq!(files("1").max_files, 1);
    assert_eq!(files("30").max_files, 30);
    for refused in ["0", "31", "-1", "muchos"] {
        let config = files(refused);
        assert_eq!(config.max_files, 7, "{refused}");
        assert_eq!(config.invalid, ["SEALEDLINES_LOG_FILES"], "{refused}");
    }
}

/// Variable que distingue al proceso hijo de la prueba siguiente.
const CHILD: &str = "SEALEDLINES_TEST_READS_THE_ENVIRONMENT";

/// La configuración del proceso sale de su entorno. La prueba se relanza a
/// sí misma con las variables puestas, en lugar de cambiar el entorno del
/// proceso que comparten las demás.
#[test]
fn process_configuration_is_read_from_its_environment() {
    if std::env::var_os(CHILD).is_some() {
        let config = sealedlines_diagnostics::Config::from_env();
        assert_eq!(config.level, LevelFilter::OFF);
        assert_eq!(config.max_files, 3);
        assert_eq!(config.invalid, ["SEALEDLINES_LOG_FORMAT"]);
        return;
    }
    let child = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "process_configuration_is_read_from_its_environment",
            "--exact",
        ])
        .env(CHILD, "1")
        .env("SEALEDLINES_LOG_LEVEL", "off")
        .env("SEALEDLINES_LOG_FILES", "3")
        .env("SEALEDLINES_LOG_FORMAT", "xml")
        .env_remove("SEALEDLINES_LOG_DIR")
        .output()
        .unwrap();
    let output = String::from_utf8_lossy(&child.stdout);
    assert!(child.status.success(), "{output}");
    // El hijo ejecutó la prueba: no se quedó sin encontrarla.
    assert!(output.contains("1 passed"), "{output}");
}
