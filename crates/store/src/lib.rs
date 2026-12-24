//! Adaptadores del sistema: almacén cifrado, coacción y borrado, privacidad
//! de archivos, archivos de intercambio, reloj y azar. Es la única capa que
//! toca el disco, el reloj, el generador del sistema y el motor SQLCipher;
//! implementa los puertos de `app` y el de azar del dominio.
mod clock;
pub(crate) mod duress;
mod entropy;
mod files;
mod gate;
pub(crate) mod privacy;
mod vault;

pub use clock::SystemClock;
pub use entropy::SystemEntropy;
pub use files::DiskFiles;
pub use gate::VaultGate;

/// Casos de uso compuestos sobre los adaptadores reales, solo con la
/// característica `testing`.
#[cfg(feature = "testing")]
pub mod test_support;
#[cfg(test)]
mod tests;
