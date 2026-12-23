//! Acceso de las pruebas al estado guardado de un almacén. Solo existe con
//! la característica `testing`.
use super::apply_key;
use rusqlite::{Connection, OpenFlags};
use std::path::Path;

/// Segunda conexión al archivo de un almacén que otra sesión tiene abierto.
/// Solo para pruebas de otros módulos que dañan el estado guardado.
pub fn raw_connection(store: &Path, phrase: &str) -> rusqlite::Result<Connection> {
    let connection = Connection::open_with_flags(
        store,
        OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?;
    assert!(apply_key(&connection, phrase));
    Ok(connection)
}
