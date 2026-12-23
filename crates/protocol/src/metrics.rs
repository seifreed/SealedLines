//! Medida de duraciones para el diagnóstico. Es la única lectura del reloj
//! del dominio y no sale de él: lo que decide algo (caducidades) recibe la
//! hora por parámetro, y cada capa de fuera mide con su propio reloj.
use std::time::Instant;

/// Cronómetro de una operación, en marcha desde [`start`].
#[derive(Clone, Copy)]
pub(crate) struct Stopwatch {
    started: Instant,
}

/// Pone en marcha un cronómetro.
pub(crate) fn start() -> Stopwatch {
    Stopwatch {
        started: Instant::now(),
    }
}

impl Stopwatch {
    /// Milisegundos transcurridos desde la puesta en marcha, saturados.
    pub(crate) fn elapsed_ms(self) -> u64 {
        u64::try_from(self.started.elapsed().as_millis()).unwrap_or(u64::MAX)
    }
}
