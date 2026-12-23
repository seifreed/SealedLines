//! Almacenes independientes con SQLCipher real. Nunca hay recuperación en claro.
mod cases;
mod error;
mod lockfile;
mod open;
mod outbox;
mod schema;

use error::Failure;
pub(crate) use lockfile::lock_file;
pub(crate) use open::{announce_current, apply_key, phrase_opens, refuse_as_wrong_phrase};
pub(crate) use sealedlines_app::{Mode, VaultError};

use rusqlite::Connection;
use std::fs::File;

/// Los eventos de los submódulos salen con el componente del módulo padre.
const LOG_TARGET: &str = module_path!();

/// Almacén cifrado de un modo, abierto y con el bloqueo de sesión tomado. Al
/// soltarlo se cierra.
pub(crate) struct Vault {
    /// Conexión SQLCipher con la clave ya entregada.
    connection: Connection,
    /// Bloqueo de sesión: vive lo que el almacén.
    _lock: File,
    /// Modo al que pertenece.
    mode: Mode,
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
    /// El almacén solo guarda y carga expedientes de su modo.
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
}

/// Acceso de las pruebas al estado guardado, solo con la característica `testing`.
#[cfg(feature = "testing")]
pub(crate) mod test_support;
#[cfg(test)]
mod tests;
