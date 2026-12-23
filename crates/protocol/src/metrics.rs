//! Medida de duraciones para el diagnóstico.
use std::time::Instant;

/// Milisegundos transcurridos desde `started`, saturados.
pub(crate) fn elapsed_ms(started: Instant) -> u64 {
    u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX)
}
