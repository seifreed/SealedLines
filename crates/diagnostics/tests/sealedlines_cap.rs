//! Tamaño máximo del archivo diario: al alcanzarlo se deja de escribir y lo
//! que no entra se cuenta. Es una defensa: nada de lo que haga quien
//! registra puede hacer crecer el archivo de un día por encima de su tope.

use std::io::Write;
use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::{Arc, Mutex};

use sealedlines_diagnostics::Monitor;
use sealedlines_diagnostics::testing::capped_file;

/// Archivo en memoria que la prueba puede leer mientras otro escribe.
#[derive(Clone, Default)]
struct Shared(Arc<Mutex<Vec<u8>>>);
impl Shared {
    fn len(&self) -> usize {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).len()
    }
}
impl Write for Shared {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .extend_from_slice(bytes);
        Ok(bytes.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// Línea sintética de diez bytes.
const LINE: &[u8] = b"123456789\n";

/// El archivo admite líneas hasta llenarse justo: la que lo haría pasar del
/// tope no se escribe, ni entera ni a medias, y consta como perdida.
#[test]
fn file_takes_lines_up_to_its_limit_exactly_and_counts_the_rest() {
    let (file, monitor) = (Shared::default(), Monitor::default());
    let mut capped = capped_file(file.clone(), 30, 0, || 0, &monitor);
    for written in [10, 20, 30] {
        capped.write_all(LINE).unwrap();
        assert_eq!(file.len(), written);
        assert!(monitor.health().is_complete());
    }
    for lost in 1..=4 {
        // Quien registra no se entera: la escritura no falla.
        capped.write_all(LINE).unwrap();
        assert_eq!(file.len(), 30);
        assert_eq!(monitor.health().capped_lines, lost);
    }
    assert!(!monitor.health().is_complete());
    let rest = monitor.health();
    assert_eq!(
        (rest.write_failures, rest.suppressed, rest.dropped_lines),
        (0, 0, 0)
    );
}

/// Una línea que no cabe en lo que queda no se parte: se pierde entera, y
/// una más corta que sí cabe se sigue escribiendo.
#[test]
fn line_that_does_not_fit_in_what_is_left_is_lost_whole() {
    let (file, monitor) = (Shared::default(), Monitor::default());
    let mut capped = capped_file(file.clone(), 15, 0, || 0, &monitor);
    capped.write_all(LINE).unwrap();
    capped.write_all(LINE).unwrap();
    assert_eq!(file.len(), 10);
    assert_eq!(monitor.health().capped_lines, 1);
    capped.write_all(b"1234\n").unwrap();
    assert_eq!(file.len(), 15);
    assert_eq!(monitor.health().capped_lines, 1);
}

/// El tope es del archivo, no de cada arranque: lo que el archivo de hoy ya
/// tenía cuenta.
#[test]
fn bytes_the_file_already_had_count_towards_its_limit() {
    let (file, monitor) = (Shared::default(), Monitor::default());
    let mut capped = capped_file(file.clone(), 30, 15, || 0, &monitor);
    capped.write_all(LINE).unwrap();
    capped.write_all(LINE).unwrap();
    assert_eq!(file.len(), 10);
    assert_eq!(monitor.health().capped_lines, 1);
}

/// Al cambiar el día el archivo es otro y vuelve a admitir su tope entero;
/// lo perdido el día anterior sigue contado.
#[test]
fn next_day_starts_a_new_file_with_its_whole_limit() {
    let (file, monitor) = (Shared::default(), Monitor::default());
    let day = Arc::new(AtomicI32::new(7));
    let today = day.clone();
    let mut capped = capped_file(
        file.clone(),
        20,
        0,
        move || today.load(Ordering::SeqCst),
        &monitor,
    );
    for _ in 0..3 {
        capped.write_all(LINE).unwrap();
    }
    assert_eq!((file.len(), monitor.health().capped_lines), (20, 1));
    day.store(8, Ordering::SeqCst);
    for _ in 0..3 {
        capped.write_all(LINE).unwrap();
    }
    assert_eq!((file.len(), monitor.health().capped_lines), (40, 2));
}
