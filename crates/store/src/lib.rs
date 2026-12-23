//! Adaptadores del sistema: almacén cifrado, coacción y borrado, privacidad
//! de archivos, archivos de intercambio y reloj. Es la única capa que toca el
//! disco, el reloj y el motor SQLCipher; implementa los puertos de `app`.
mod clock;
pub(crate) mod duress;
mod files;
mod gate;
pub(crate) mod privacy;
/// Almacén cifrado con SQLCipher: implementa `CaseStore`.
pub mod vault;

pub use clock::SystemClock;
pub use files::DiskFiles;
pub use gate::VaultGate;

/// Casos de uso compuestos sobre los adaptadores reales, solo con la
/// característica `testing`.
#[cfg(feature = "testing")]
pub mod test_support;
#[cfg(test)]
mod tests;
