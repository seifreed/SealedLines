//! Azar del sistema.
use sealedlines_protocol::{Entropy, EntropyUnavailable};

/// Generador criptográfico del sistema operativo, por `getrandom`. Es la
/// única fuente de azar que se conecta al dominio en producción.
#[derive(Clone, Copy, Debug, Default)]
pub struct SystemEntropy;

impl Entropy for SystemEntropy {
    fn fill(&mut self, bytes: &mut [u8]) -> Result<(), EntropyUnavailable> {
        getrandom::fill(bytes).map_err(|_| EntropyUnavailable)
    }
}
