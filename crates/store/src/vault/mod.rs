//! Almacenes independientes con SQLCipher real. Nunca hay recuperación en claro.
mod cases;
mod error;
mod lockfile;
mod open;
mod outbox;
mod port;
mod schema;

pub(crate) use error::Failure;
pub(crate) use lockfile::lock_file;
pub(crate) use open::{apply_key, phrase_opens, validate_phrase};
pub use sealedlines_app::{Mode, VaultError};

use rusqlite::Connection;
use std::fs::File;

/// Los eventos de los submódulos salen con el componente del módulo padre.
const LOG_TARGET: &str = module_path!();

/// Almacén cifrado de un modo, abierto y con el bloqueo de sesión tomado. Al
/// soltarlo se cierra.
pub struct Vault {
    connection: Connection,
    _lock: File,
    mode: Mode,
    cipher_version: String,
    // Solo un almacén que llegó a entregarse abierto anuncia su cierre.
    open: bool,
}
impl Drop for Vault {
    fn drop(&mut self) {
        if self.open {
            tracing::info!(
                target: LOG_TARGET,
                event_name = "vault.close",
                mode = self.mode.name(),
                "Almacén cerrado"
            );
        }
    }
}
impl Vault {
    pub(crate) fn require(&self, mode: Mode) -> Result<(), VaultError> {
        if self.mode != mode {
            tracing::warn!(
                target: LOG_TARGET,
                event_name = "vault.mode_mismatch",
                mode = self.mode.name(),
                error_code = VaultError::Mode.code(),
                "La operación pertenece al otro modo del almacén"
            );
            return Err(VaultError::Mode);
        }
        Ok(())
    }
    /// Modo al que pertenece este almacén.
    pub fn mode(&self) -> Mode {
        self.mode
    }
    /// Versión de SQLCipher que informa el motor.
    pub fn cipher_version(&self) -> &str {
        &self.cipher_version
    }
    /// Cierra el almacén y suelta el bloqueo de sesión.
    pub fn lock(self) {
        drop(self);
    }
}

/// Acceso de las pruebas al estado guardado, solo con la característica `testing`.
#[cfg(feature = "testing")]
pub mod test_support;
#[cfg(test)]
mod tests;
