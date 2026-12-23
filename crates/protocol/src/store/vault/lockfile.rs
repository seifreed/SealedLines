//! Bloqueo de sesión: un archivo junto al almacén que solo una sesión retiene.
use super::{Failure, VaultError, error::io_code};
use std::{
    fs::{File, OpenOptions, TryLockError},
    path::Path,
};

const LOCK_EXTENSION: &str = "lock";

pub(crate) fn lock_file(path: &Path) -> Result<File, VaultError> {
    let path = path.with_added_extension(LOCK_EXTENSION);
    if let Ok(metadata) = std::fs::symlink_metadata(&path)
        && !metadata.file_type().is_file()
    {
        return Err(Failure::lock("not_regular", VaultError::Open, None).reported());
    }
    let mut options = OpenOptions::new();
    options.read(true).write(true).create(true).truncate(false);
    #[cfg(unix)]
    crate::store::privacy::owner_only(&mut options);
    let file = options
        .open(&path)
        .map_err(|e| Failure::lock("open", VaultError::Open, Some(io_code(&e))).reported())?;
    #[cfg(windows)]
    crate::store::privacy::restrict(&path).map_err(|_| VaultError::Open)?;
    file.try_lock().map_err(|e| lock_refused(&e).reported())?;
    // No borrar el archivo de bloqueo: otra sesión podría conservar su inode abierto.
    Ok(file)
}

fn lock_refused(error: &TryLockError) -> Failure<'static> {
    match error {
        TryLockError::WouldBlock => {
            Failure::lock("held", VaultError::Locked, Some("WouldBlock".into()))
        }
        TryLockError::Error(e) => Failure::lock("lock", VaultError::Locked, Some(io_code(e))),
    }
}
