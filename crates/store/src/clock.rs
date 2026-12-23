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
