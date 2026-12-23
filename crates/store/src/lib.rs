//! Adaptadores del sistema: almacén cifrado, coacción y borrado, privacidad
//! de archivos, archivos de intercambio y reloj. Es la única capa que toca el
//! disco, el reloj y el motor SQLCipher; implementa los puertos de `app`.
mod clock;
pub(crate) mod duress;
mod files;
mod gate;
pub(crate) mod privacy;
pub mod vault;

pub use clock::SystemClock;
pub use files::DiskFiles;
pub use gate::VaultGate;

#[cfg(feature = "testing")]
pub mod test_support;
#[cfg(test)]
mod tests;
