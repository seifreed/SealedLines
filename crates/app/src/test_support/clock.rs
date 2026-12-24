//! Reloj que mueve la prueba.
use super::locked;
use crate::ports::Clock;
use std::{
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

/// Reloj que solo avanza cuando la prueba lo dice. Sus copias comparten la hora.
#[derive(Clone)]
pub struct FakeClock {
    origin: Instant,
    /// Tiempo transcurrido en el reloj monótono y hora de pared.
    hands: Arc<Mutex<(Duration, Duration)>>,
}
impl Default for FakeClock {
    fn default() -> Self {
        Self::new()
    }
}
impl FakeClock {
    /// Hora de pared inicial: un instante cualquiera lejos de la época.
    const START: Duration = Duration::from_secs(1_800_000_000);

    /// Reloj detenido en una hora fija.
    pub fn new() -> Self {
        Self {
            origin: Instant::now(),
            hands: Arc::new(Mutex::new((Duration::ZERO, Self::START))),
        }
    }
    /// Pasa el tiempo en los dos relojes.
    pub fn advance(&self, time: Duration) {
        let mut hands = locked(&self.hands);
        hands.0 += time;
        hands.1 += time;
    }
    /// Alguien atrasa el reloj de pared; el monótono no retrocede.
    pub fn turn_back(&self, time: Duration) {
        let mut hands = locked(&self.hands);
        hands.1 = hands.1.saturating_sub(time);
    }
}
impl Clock for FakeClock {
    fn now(&self) -> Instant {
        self.origin + locked(&self.hands).0
    }
    fn wall(&self) -> Duration {
        locked(&self.hands).1
    }
}
