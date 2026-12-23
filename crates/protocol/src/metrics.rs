//! Medida de duraciones para el diagnóstico. Es la única lectura del reloj
//! del dominio: lo que decide algo (caducidades) recibe la hora por parámetro.
use std::time::Instant;

/// Cronómetro de una operación, en marcha desde [`start`].
#[derive(Clone, Copy)]
pub struct Stopwatch {
    started: Instant,
}

/// Pone en marcha un cronómetro.
pub fn start() -> Stopwatch {
    Stopwatch {
        started: Instant::now(),
    }
}

impl Stopwatch {
    /// Milisegundos transcurridos desde la puesta en marcha, saturados.
    pub fn elapsed_ms(self) -> u64 {
        u64::try_from(self.started.elapsed().as_millis()).unwrap_or(u64::MAX)
    }
}
