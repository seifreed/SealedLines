//! Si el archivo de registro no puede abrirse, la aplicación continúa solo
//! con stderr y lo deja dicho.
//!
//! El registro global se instala una vez por proceso y escribe en el stderr
//! real, que la prueba no puede leer desde dentro. Por eso se relanza a sí
//! misma como proceso hijo: el hijo instala el registro sobre una carpeta
//! inservible y el padre lee lo que el hijo dejó en su stderr.

use sealedlines_diagnostics::{Config, Format, init};
use serde_json::Value;
use std::{path::PathBuf, process::Command};

/// Carpeta inservible que el padre entrega al hijo. Que esté definida es lo
/// que distingue al hijo.
const BLOCKED: &str = "SEALEDLINES_TEST_BLOCKED_DIRECTORY";
const TEST: &str = "unusable_directory_is_said_on_stderr_and_logging_goes_on";

/// Papel del hijo: instala el registro sobre la carpeta inservible, escribe
/// un evento y prueba que una segunda instalación tampoco falla.
fn log_over(blocked: PathBuf) {
    let config = Config {
        format: Format::Json,
        directory: Some(blocked),
        ..Config::default()
    };
    let guard = init(&config);
    tracing::error!(event_name = "x.y", "sigue funcionando");
    drop(guard);
    // Una segunda instalación tampoco falla: se conserva la primera.
    let again = init(&Config::default());
    tracing::error!(event_name = "x.z", "sin efecto adverso");
    drop(again);
}

/// Eventos que el hijo dejó en su stderr, en orden.
fn events_of(stderr: &str) -> serde_json::Result<Vec<Value>> {
    stderr
        .lines()
        .filter(|line| line.starts_with('{'))
        .map(serde_json::from_str)
        .collect()
}

#[test]
fn unusable_directory_is_said_on_stderr_and_logging_goes_on() {
    if let Some(blocked) = std::env::var_os(BLOCKED) {
        log_over(PathBuf::from(blocked));
        return;
    }
    let root = tempfile::tempdir().unwrap();
    let occupied = root.path().join("ocupado");
    std::fs::write(&occupied, "no es un directorio").unwrap();
    let blocked = occupied.join("registro");
    let child = Command::new(std::env::current_exe().unwrap())
        .args([TEST, "--exact", "--nocapture"])
        .env(BLOCKED, &blocked)
        .output()
        .unwrap();
    let stderr = String::from_utf8(child.stderr).unwrap();
    assert!(child.status.success(), "{stderr}");
    assert_eq!(
        std::fs::read_to_string(&occupied).unwrap(),
        "no es un directorio"
    );

    let events = events_of(&stderr).unwrap();
    let names: Vec<_> = events
        .iter()
        .map(|event| event["event_name"].as_str().unwrap())
        .collect();
    assert_eq!(
        names,
        ["log.initialized", "log.file_unavailable", "x.y", "x.z"]
    );
    assert_eq!(events[0]["file"], false);
    let unavailable = &events[1];
    assert_eq!(unavailable["level"], "WARN");
    assert_eq!(unavailable["component"], "diagnostics");
    // La clase del fallo, sin la ruta: su nombre depende del sistema.
    let kind = unavailable["error_type"].as_str().unwrap();
    assert!(
        !kind.is_empty() && kind.bytes().all(|byte| byte.is_ascii_alphabetic()),
        "{kind}"
    );
    assert!(!stderr.contains(root.path().to_str().unwrap()), "{stderr}");
}
