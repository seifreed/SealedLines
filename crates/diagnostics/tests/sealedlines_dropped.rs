//! El registro en archivo nunca detiene a la aplicación: cuando el disco no
//! da abasto, las líneas que no caben en memoria se descartan y se cuentan.

use std::io::Write;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

use sealedlines_diagnostics::Monitor;
use sealedlines_diagnostics::testing::{capture, file_writer, named};

/// Archivo que no termina de escribir hasta que la prueba lo suelta, y que
/// avisa cuando recibe la primera línea.
struct Stalled {
    started: Sender<()>,
    release: Receiver<()>,
}
impl Write for Stalled {
    fn write(&mut self, line: &[u8]) -> std::io::Result<usize> {
        let _ = self.started.send(());
        let _ = self.release.recv();
        Ok(line.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// Lo que espera la prueba antes de dar por detenido al que registra.
const PATIENCE: Duration = Duration::from_secs(60);
/// Líneas que se registran de más con el búfer ya lleno.
const EXCESS: usize = 7;

struct BrokenWriter;
impl Write for BrokenWriter {
    fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
        Err(std::io::Error::other("CONTENIDO_PRIVADO_DEL_ERROR"))
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Err(std::io::Error::other("RUTA_PRIVADA_DEL_ERROR"))
    }
}

#[test]
fn line_the_file_cannot_take_is_dropped_and_counted_without_blocking() {
    let (started, first_line) = channel();
    let (release, stalled) = channel();
    let file = Stalled {
        started,
        release: stalled,
    };
    let monitor = Monitor::default();
    let health = || monitor.health();
    let (mut writer, guard, buffered) = file_writer(file, &monitor);
    assert_eq!(health().dropped_lines, 0);
    // La primera línea sale del búfer y se queda a medio escribir.
    writer.write_all(b"primera\n").unwrap();
    first_line.recv_timeout(PATIENCE).unwrap();
    let (done, finished) = channel();
    let burst = std::thread::spawn(move || {
        for _ in 0..buffered + EXCESS {
            let _ = writer.write_all(b"linea\n");
        }
        let _ = done.send(());
    });
    // Quien registra termina aunque el archivo siga detenido.
    assert!(
        finished.recv_timeout(PATIENCE).is_ok(),
        "registrar no debe esperar al archivo"
    );
    assert_eq!(buffered, 4096);
    assert_eq!(health().dropped_lines, u64::try_from(EXCESS).unwrap());
    assert!(!health().is_complete());
    drop(release);
    burst.join().unwrap();
    drop(guard);
}

#[test]
fn file_write_and_flush_failures_are_counted_without_revealing_their_text() {
    let monitor = Monitor::default();
    let (mut writer, guard, _) = file_writer(BrokenWriter, &monitor);
    writer.write_all(b"evento sintetico\n").unwrap();
    drop(guard);
    assert!(monitor.health().write_failures >= 2);
    assert!(!monitor.health().is_complete());
}

#[test]
fn closing_event_includes_a_flush_failure() {
    let (_, events) = capture(|| {
        let monitor = Monitor::default();
        let (_, guard, _) = file_writer(BrokenWriter, &monitor);
        drop(guard);
    });
    let incomplete = named(&events, "log.incomplete");
    assert_eq!(incomplete.len(), 1);
    assert!(incomplete[0]["write_failures"].as_u64().unwrap() >= 1);
}
