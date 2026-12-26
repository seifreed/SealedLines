//! Registro global del proceso: archivo, retención, vaciado y fallos no controlados.
//! Un único test, porque el registro global solo se instala una vez por proceso.

use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};

use sealedlines_diagnostics::{Config, Format, init, install_panic_hook};
use serde_json::Value;
use tracing::level_filters::LevelFilter;

/// Los ayudantes devuelven el fallo; la prueba decide detenerse con él.
type Checked<T = ()> = Result<T, Box<dyn std::error::Error>>;

const SECRET: &str = "CONTENIDO_PRIVADO_DEL_FALLO";

/// Archivos de días pasados, para que la retención tenga algo que borrar.
///
/// La retención ordena por instante de creación, no por nombre, y en Linux
/// ese instante avanza a saltos de hasta 10 ms: sin la pausa, varios archivos
/// nacen en el mismo y cuáles sobreviven queda al azar.
fn seed_old_files(directory: &Path) -> Checked {
    for day in 1..=6 {
        fs::write(
            directory.join(format!("sealedlines.2020-01-0{day}.jsonl")),
            "{}\n",
        )?;
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    Ok(())
}

/// Comprueba la retención y devuelve el nombre del archivo vigente.
///
/// De los seis archivos sembrados quedan los dos más recientes, y con ellos el
/// de hoy: tres en total, ni uno más (no se retiene de más) ni uno menos (no
/// se borra lo que la retención permite conservar).
fn retained_current_file(directory: &Path) -> Checked<String> {
    let mut files = Vec::new();
    for entry in fs::read_dir(directory)? {
        let name = entry?.file_name().into_string();
        files.push(name.map_err(|_| "nombre de archivo no UTF-8")?);
    }
    files.sort();
    let [older, newer, current] = files.as_slice() else {
        return Err(format!("retención de 3 archivos: {files:?}").into());
    };
    assert_eq!(older, "sealedlines.2020-01-05.jsonl");
    assert_eq!(newer, "sealedlines.2020-01-06.jsonl");
    assert!(
        is_dated(current),
        "el archivo vigente lleva su fecha: {current}"
    );
    Ok(current.clone())
}

/// `sealedlines.AAAA-MM-DD.jsonl`: el nombre de un archivo diario.
fn is_dated(name: &str) -> bool {
    name.strip_prefix("sealedlines.")
        .and_then(|rest| rest.strip_suffix(".jsonl"))
        .is_some_and(|date| {
            date.len() == 10
                && date.bytes().enumerate().all(|(index, byte)| match index {
                    4 | 7 => byte == b'-',
                    _ => byte.is_ascii_digit(),
                })
        })
}

fn assert_events_without_panic_message(content: &str) -> Checked {
    let events = content
        .lines()
        .map(serde_json::from_str)
        .collect::<Result<Vec<Value>, _>>()?;
    let names = events
        .iter()
        .map(|event| event["event_name"].as_str())
        .collect::<Option<Vec<&str>>>()
        .ok_or("evento sin nombre")?;
    assert_eq!(
        names,
        [
            "log.initialized",
            "config.invalid",
            "app.started",
            "process.panic"
        ]
    );
    let [initialized, invalid, _started, panic] = events.as_slice() else {
        return Err("se esperaban cuatro eventos".into());
    };
    // Los eventos del propio registro salen con un componente fijo, estén
    // en el archivo que estén.
    for own in [initialized, invalid, panic] {
        assert_eq!(
            own.get("component").and_then(Value::as_str),
            Some("diagnostics")
        );
    }
    assert_eq!(initialized.get("file"), Some(&Value::Bool(true)));
    assert_eq!(
        invalid.get("key").and_then(Value::as_str),
        Some("SEALEDLINES_LOG_FORMAT")
    );
    assert_eq!(invalid.get("level").and_then(Value::as_str), Some("WARN"));
    assert_eq!(panic.get("level").and_then(Value::as_str), Some("ERROR"));
    let location = panic
        .get("location")
        .and_then(Value::as_str)
        .ok_or("fallo sin ubicación")?;
    assert!(
        location.starts_with("sealedlines_process.rs:"),
        "{location}"
    );
    assert!(
        !content.contains(SECRET),
        "el mensaje del pánico no se registra"
    );
    Ok(())
}

#[test]
fn file_is_rotated_with_retention_flushed_on_close_and_a_panic_carries_no_content() {
    let root = tempfile::tempdir().unwrap();
    let directory = root.path().join("registro");
    fs::create_dir(&directory).unwrap();
    seed_old_files(&directory).unwrap();
    let config = Config {
        level: LevelFilter::DEBUG,
        format: Format::Json,
        directory: Some(directory.clone()),
        max_files: 3,
        invalid: vec!["SEALEDLINES_LOG_FORMAT"],
        ..Config::default()
    };
    let guard = init(&config);
    // El aviso anterior al nuestro: en desarrollo se le sigue llamando, para
    // que el fallo se vea en la consola; en producción, no.
    static PREVIOUS_HOOK_CALLS: AtomicUsize = AtomicUsize::new(0);
    std::panic::set_hook(Box::new(|_| {
        PREVIOUS_HOOK_CALLS.fetch_add(1, Ordering::Relaxed);
    }));
    install_panic_hook();
    tracing::info!(
        event_name = "app.started",
        version = "0.1.0",
        "Aplicación iniciada"
    );
    tracing::trace!(event_name = "oculto", "por debajo del nivel");
    let panicked = std::panic::catch_unwind(|| panic!("{SECRET}"));
    assert!(panicked.is_err());
    assert_eq!(
        PREVIOUS_HOOK_CALLS.load(Ordering::Relaxed),
        usize::from(cfg!(debug_assertions))
    );
    drop(guard); // vacía el búfer del escritor en segundo plano

    let current = retained_current_file(&directory).unwrap();
    let content = fs::read_to_string(directory.join(current)).unwrap();
    assert_events_without_panic_message(&content).unwrap();
    assert!(!content.contains(root.path().to_str().unwrap()));
}
