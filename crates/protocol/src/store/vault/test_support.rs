//! Acceso de las pruebas al estado guardado de un almacén.
use super::Vault;
use rusqlite::Connection;

impl Vault {
    /// Solo para pruebas de otros módulos que dañan el estado guardado.
    pub(crate) fn test_connection(&self) -> &Connection {
        &self.connection
    }
}
