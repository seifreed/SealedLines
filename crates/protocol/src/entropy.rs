//! Azar del dominio: identificadores, la clave de emisión y el
//! desplazamiento del tramo. El dominio no abre ninguna fuente de azar: la
//! recibe por el puerto [`Entropy`], que quien compone la aplicación conecta
//! al generador criptográfico del sistema. Aquí solo se entregan esos bytes
//! a bibliotecas mantenidas (`p256`, `uuid`, `rand`), que son las que
//! construyen cada valor; fuera de este módulo no se pide azar. Ninguna regla
//! depende de estos valores: solo deben ser únicos e impredecibles. Las sales
//! de las revelaciones las genera la biblioteca de SD-JWT al emitir.
use p256::{SecretKey, elliptic_curve::Generate};
use rand::{
    RngExt, SeedableRng,
    rand_core::{TryCryptoRng, TryRng},
    rngs::StdRng,
};
use std::fmt;

/// La fuente de azar no pudo entregar bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EntropyUnavailable;
impl fmt::Display for EntropyUnavailable {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("ENTROPY_UNAVAILABLE")
    }
}
impl std::error::Error for EntropyUnavailable {}

/// Fuente de azar criptográfico. Quien la implementa debe entregar bytes del
/// generador criptográfico del sistema: de ellos salen las claves de emisión.
pub trait Entropy {
    /// Rellena `bytes` enteros con azar, o no toca nada útil y falla.
    fn fill(&mut self, bytes: &mut [u8]) -> Result<(), EntropyUnavailable>;
}

/// La fuente inyectada, con la forma que piden las bibliotecas.
struct Injected<'a>(&'a mut dyn Entropy);
impl TryRng for Injected<'_> {
    type Error = EntropyUnavailable;
    fn try_next_u32(&mut self) -> Result<u32, Self::Error> {
        let mut bytes = [0; size_of::<u32>()];
        self.0.fill(&mut bytes)?;
        Ok(u32::from_le_bytes(bytes))
    }
    fn try_next_u64(&mut self) -> Result<u64, Self::Error> {
        let mut bytes = [0; size_of::<u64>()];
        self.0.fill(&mut bytes)?;
        Ok(u64::from_le_bytes(bytes))
    }
    fn try_fill_bytes(&mut self, dst: &mut [u8]) -> Result<(), Self::Error> {
        self.0.fill(dst)
    }
}
/// El contrato de [`Entropy`] exige una fuente criptográfica.
impl TryCryptoRng for Injected<'_> {}

/// Identificador nuevo e impredecible (UUID v4), como texto.
pub(crate) fn identifier(entropy: &mut dyn Entropy) -> Result<String, EntropyUnavailable> {
    let mut bytes = [0; 16];
    entropy.fill(&mut bytes)?;
    Ok(uuid::Builder::from_random_bytes(bytes)
        .into_uuid()
        .to_string())
}

/// Clave privada P-256 nueva.
pub(crate) fn signing_key(entropy: &mut dyn Entropy) -> Result<SecretKey, EntropyUnavailable> {
    SecretKey::try_generate_from_rng(&mut Injected(entropy))
}

/// Desplazamiento del tramo en un recibo v2. Entero uniforme en `0..=max`,
/// sin sesgo: lo muestrea `rand` con su generador criptográfico, sembrado con
/// la fuente inyectada.
pub(crate) fn uniform(entropy: &mut dyn Entropy, max: u16) -> Result<u16, EntropyUnavailable> {
    let mut generator = StdRng::try_from_rng(&mut Injected(entropy))?;
    Ok(generator.random_range(0..=max))
}

#[cfg(test)]
mod tests;
