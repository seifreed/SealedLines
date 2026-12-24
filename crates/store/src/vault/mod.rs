//! Almacenes independientes con SQLCipher real. Nunca hay recuperación en claro.
mod cases;
mod create;
mod error;
mod lockfile;
mod open;
mod outbox;
mod schema;

pub(crate) use create::store_exists;
use error::Failure;
pub(crate) use lockfile::{lock_file, take_lock};
pub(crate) use open::{announce_current, apply_key, phrase_opens, refuse_as_wrong_phrase};
pub(crate) use sealedlines_app::{Mode, VaultError};

use rusqlite::Connection;
use std::{fs::File, marker::PhantomData};

/// Los eventos de los submódulos salen con el componente del módulo padre.
pub(crate) const LOG_TARGET: &str = module_path!();

/// Lado de la conversación de un almacén, como tipo: lo que solo vale para
/// la fuente o para el lector se implementa para su lado y no existe para el
/// otro, así que no hay nada que comprobar al ejecutar.
pub(crate) trait Side {
    /// Modo que el lado representa.
    const MODE: Mode;
}
/// Lado de quien emite.
pub(crate) struct SourceSide;
impl Side for SourceSide {
    const MODE: Mode = Mode::Source;
}
/// Lado de quien comprueba.
pub(crate) struct ViewerSide;
impl Side for ViewerSide {
    const MODE: Mode = Mode::Viewer;
}

/// Almacén cifrado de la fuente.
pub(crate) type SourceVault = Vault<SourceSide>;
/// Almacén cifrado del lector.
pub(crate) type ViewerVault = Vault<ViewerSide>;

/// Almacén cifrado de un modo, abierto y con el bloqueo de sesión tomado. Al
/// soltarlo se cierra.
pub(crate) struct Vault<M: Side> {
    /// Conexión SQLCipher con la clave ya entregada.
    connection: Connection,
    /// Bloqueo de sesión: vive lo que el almacén.
    _lock: File,
    /// Lado al que pertenece.
    side: PhantomData<M>,
    // Solo un almacén que llegó a entregarse abierto anuncia su cierre.
    open: bool,
}
impl<M: Side> Drop for Vault<M> {
    fn drop(&mut self) {
        if self.open {
            tracing::info!(
                target: LOG_TARGET,
                event_name = "vault.close",
                mode = self.mode().name(),
                "Almacén cerrado"
            );
        }
    }
}
impl<M: Side> Vault<M> {
    /// Modo al que pertenece.
    pub(crate) fn mode(&self) -> Mode {
        M::MODE
    }
}

/// Acceso de las pruebas al estado guardado, solo con la característica `testing`.
#[cfg(feature = "testing")]
pub(crate) mod test_support;
#[cfg(test)]
mod tests;
