//! El tope de tamaño sobre el archivo diario de verdad: el registro global,
//! instalado sobre una carpeta en la que el archivo de hoy ya existe, deja
//! de escribir en él al llegar al tope y lo cuenta. Un único test, porque el
//! registro global solo se instala una vez por proceso.

use std::fs;

use sealedlines_diagnostics::{Config, Format, init};
use time::OffsetDateTime;
use tracing::level_filters::LevelFilter;

/// Lo que el archivo de hoy ya ocupa antes de arrancar.
const ALREADY: usize = 1000;
/// Tope del archivo: lo que ya había y sitio para muy pocas líneas más.
const LIMIT: u64 = 2000;
/// Eventos que se registran: muchos más de los que caben.
const EVENTS: u64 = 20;

#[test]
fn daily_file_stops_growing_at_its_limit_and_what_is_left_out_is_counted() {
    let root = tempfile::tempdir().unwrap();
    let directory = root.path().join("registro");
    fs::create_dir(&directory).unwrap();
    let date = OffsetDateTime::now_utc().date();
    let name = format!(
        "sealedlines.{:04}-{:02}-{:02}.jsonl",
        date.year(),
        u8::from(date.month()),
        date.day()
    );
    let today = directory.join(name);
    fs::write(&today, vec![b'\n'; ALREADY]).unwrap();
    let config = Config {
        level: LevelFilter::INFO,
        format: Format::Json,
        directory: Some(directory.clone()),
        max_file_bytes: LIMIT,
        // El límite de ráfaga no es lo que se prueba aquí.
        burst: u32::MAX,
        ..Config::default()
    };
    let guard = init(&config);
    assert!(guard.health().is_complete());
    for _ in 0..EVENTS {
        tracing::info!(event_name = "cap.filler", "Evento ficticio de relleno");
    }
    // Soltar el guardián vacía el búfer: después no llega nada más.
    let health_before_closing = {
        // El escritor va por detrás: se espera a que haya atendido todo.
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(60);
        loop {
            let health = guard.health();
            let written = fs::read_to_string(&today).unwrap();
            let lines = u64::try_from(written.lines().filter(|l| !l.is_empty()).count()).unwrap();
            // Los eventos y el aviso de arranque, entre escritos y perdidos.
            if lines + health.capped_lines == EVENTS + 1 {
                break health;
            }
            assert!(
                std::time::Instant::now() < deadline,
                "el archivo no se puso al día"
            );
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    };
    drop(guard);
    let size = fs::metadata(&today).unwrap().len();
    assert!(size <= LIMIT, "{size}");
    // Se escribió algo antes de llegar al tope, y lo demás consta perdido.
    let written = fs::read_to_string(&today).unwrap();
    let lines: Vec<_> = written.lines().filter(|line| !line.is_empty()).collect();
    assert!(!lines.is_empty());
    assert!(lines[0].contains("log.initialized"), "{}", lines[0]);
    assert!(health_before_closing.capped_lines > 0);
    assert_eq!(
        (
            health_before_closing.write_failures,
            health_before_closing.suppressed,
            health_before_closing.dropped_lines
        ),
        (0, 0, 0)
    );
    // Ningún otro archivo ha recogido lo que no cabía.
    assert_eq!(fs::read_dir(&directory).unwrap().count(), 1);
}
