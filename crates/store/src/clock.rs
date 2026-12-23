//! Reloj del sistema.
use sealedlines_app::ports::Clock;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// Reloj real del equipo.
pub struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> Instant {
        Instant::now()
    }
    fn wall(&self) -> Duration {
        // Un reloj anterior a la época se lee como la propia época.
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or(Duration::ZERO)
    }
}

/// Cronómetro de una operación del almacén, para la duración que consta en el
/// diagnóstico. No decide nada.
#[derive(Clone, Copy)]
pub(crate) struct Stopwatch {
    started: Instant,
}

impl Stopwatch {
    /// Pone en marcha un cronómetro.
    pub(crate) fn start() -> Self {
        Self {
            started: Instant::now(),
        }
    }
    /// Milisegundos transcurridos desde la puesta en marcha, saturados.
    pub(crate) fn elapsed_ms(self) -> u64 {
        u64::try_from(self.started.elapsed().as_millis()).unwrap_or(u64::MAX)
    }
}
