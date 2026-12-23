//! Registro global del proceso: archivo, retención, vaciado y fallos no controlados.
//! Un único test, porque el registro global solo se instala una vez por proceso.

use std::fs;

use sealedlines_diagnostics::{Config, Format, init, install_panic_hook};
use serde_json::Value;
use tracing::level_filters::LevelFilter;

const SECRET: &str = "CONTENIDO_PRIVADO_DEL_FALLO";

#[test]
fn archivo_rotado_con_retencion_vaciado_al_cerrar_y_panico_sin_contenido() {
    let root = tempfile::tempdir().unwrap();
    let directory = root.path().join("registro");
    fs::create_dir(&directory).unwrap();
    for day in 1..=6 {
        fs::write(
            directory.join(format!("sealedlines.2020-01-0{day}.jsonl")),
            "{}\n",
        )
        .unwrap();
    }
    let config = Config {
        level: LevelFilter::DEBUG,
        format: Format::Json,
        directory: Some(directory.clone()),
        max_files: 3,
        invalid: vec!["SEALEDLINES_LOG_FORMAT"],
        ..Config::default()
    };
    let guard = init(&config);
    install_panic_hook();
    tracing::info!(
        event_name = "app.started",
        version = "0.1.0",
        "Aplicación iniciada"
    );
    tracing::trace!(event_name = "oculto", "por debajo del nivel");
    let panicked = std::panic::catch_unwind(|| panic!("{SECRET}"));
    assert!(panicked.is_err());
    drop(guard); // vacía el búfer del escritor en segundo plano

    let mut files: Vec<_> = fs::read_dir(&directory)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    files.sort();
    assert!(files.len() <= 3, "retención de 3 archivos: {files:?}");
    let current = files.last().unwrap();
    assert!(current.starts_with("sealedlines.") && current.ends_with(".jsonl"));
    assert!(
        !current.contains("2020-01"),
        "el archivo vigente es el de hoy: {files:?}"
    );

    let content = fs::read_to_string(directory.join(current)).unwrap();
    let events: Vec<Value> = content
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    let names: Vec<&str> = events
        .iter()
        .map(|event| event["event_name"].as_str().unwrap())
        .collect();
    assert_eq!(
        names,
        [
            "log.initialized",
            "config.invalid",
            "app.started",
            "process.panic"
        ]
    );
    assert_eq!(events[0]["file"], true);
    assert_eq!(events[1]["key"], "SEALEDLINES_LOG_FORMAT");
    assert_eq!(events[1]["level"], "WARN");
    let panic = &events[3];
    assert_eq!(panic["level"], "ERROR");
    let location = panic["location"].as_str().unwrap();
    assert!(location.starts_with("process.rs:"), "{location}");
    assert!(
        !content.contains(SECRET),
        "el mensaje del pánico no se registra"
    );
    assert!(!content.contains(root.path().to_str().unwrap()));

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = fs::metadata(&directory).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o700, "directorio solo para el propietario");
    }
}
