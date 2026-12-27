//! Tamaño máximo del archivo diario: defensa para que el registro, pase lo
//! que pase con quien registra, no pueda llenar el disco.
use std::io::{self, Write};
use std::path::Path;

use time::OffsetDateTime;

use crate::{Monitor, SERVICE};

/// Día del calendario, en UTC, como número: cambia cuando el archivo rota.
pub(crate) type Today = Box<dyn Fn() -> i32 + Send>;

/// Escritor del archivo diario que deja de escribir al alcanzar su tamaño
/// máximo. Recibe una línea por escritura: la que haría pasar el archivo del
/// tope no se escribe, ni entera ni a medias, y se cuenta. Al cambiar el día
/// la cuenta empieza de cero, porque el archivo es otro.
pub(crate) struct DailyCap<W> {
    /// El archivo diario, que rota por su cuenta.
    file: W,
    /// Bytes que admite el archivo de un día.
    limit: u64,
    /// Día al que corresponde la cuenta.
    day: i32,
    /// Bytes que el archivo de ese día ya tiene.
    written: u64,
    /// De dónde sale el día de hoy.
    today: Today,
    /// Dónde se anota lo que no se escribe.
    monitor: Monitor,
}

impl<W> DailyCap<W> {
    /// Tope sobre `file`, que hoy ya tiene `written` bytes.
    pub(crate) fn new(file: W, limit: u64, written: u64, today: Today, monitor: Monitor) -> Self {
        Self {
            file,
            limit,
            day: today(),
            written,
            today,
            monitor,
        }
    }

    /// Tope sobre el archivo diario de `directory`. Cuenta lo que el archivo
    /// de hoy ya tuviera de una ejecución anterior: el tope es del archivo,
    /// no de cada arranque.
    pub(crate) fn over_directory(file: W, directory: &Path, limit: u64, monitor: Monitor) -> Self {
        let today = || OffsetDateTime::now_utc().to_julian_day();
        let date = OffsetDateTime::now_utc().date();
        // El nombre que da al archivo de hoy quien lo rota.
        let name = format!(
            "{SERVICE}.{:04}-{:02}-{:02}.jsonl",
            date.year(),
            u8::from(date.month()),
            date.day()
        );
        // Un archivo que no está, o que no se deja medir, aún no ocupa nada.
        let written = std::fs::metadata(directory.join(name)).map_or(0, |file| file.len());
        Self::new(file, limit, written, Box::new(today), monitor)
    }
}

impl<W: Write> Write for DailyCap<W> {
    fn write(&mut self, line: &[u8]) -> io::Result<usize> {
        let today = (self.today)();
        if today != self.day {
            self.day = today;
            self.written = 0;
        }
        let size = u64::try_from(line.len()).unwrap_or(u64::MAX);
        let after = self.written.saturating_add(size);
        if after > self.limit {
            // Para quien escribe, la línea está atendida: no se reintenta.
            self.monitor.count_capped_line();
            return Ok(line.len());
        }
        self.file.write_all(line)?;
        self.written = after;
        Ok(line.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        self.file.flush()
    }
}
