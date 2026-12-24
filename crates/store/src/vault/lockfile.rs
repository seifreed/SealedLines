//! Bloqueo de sesión: un archivo junto al almacén que solo una sesión retiene.
use super::{Failure, VaultError, error::io_code};
use std::{
    fs::{File, OpenOptions, TryLockError},
    path::Path,
};

const LOCK_EXTENSION: &str = "lock";

/// Toma el bloqueo de sesión del almacén `path` para abrirlo. Si no puede,
/// deja constancia y entrega el error de quien abre.
pub(crate) fn lock_file(path: &Path) -> Result<File, VaultError> {
    take_lock(path).map_err(LockRefusal::reported)
}

/// Por qué no se tomó el bloqueo de sesión, sin constancia todavía: la deja
/// quien lo pidió, que sabe para qué lo quería.
pub(crate) enum LockRefusal {
    /// El bloqueo no se pudo pedir, o lo retiene otra sesión.
    Failed(Failure<'static>),
    /// Windows no dejó reservar el archivo al usuario. Quien restringe el
    /// acceso ya lo anotó.
    #[cfg(windows)]
    Unrestricted,
}
impl LockRefusal {
    /// Otra sesión tiene abierto el almacén: el único rechazo que lo protege.
    pub(crate) fn is_held(&self) -> bool {
        match self {
            Self::Failed(failure) => failure.error() == VaultError::Locked,
            #[cfg(windows)]
            Self::Unrestricted => false,
        }
    }
    /// Deja constancia, si nadie la dejó ya, y entrega el error para quien
    /// quería abrir el almacén.
    pub(crate) fn reported(self) -> VaultError {
        match self {
            Self::Failed(failure) => failure.reported(),
            #[cfg(windows)]
            Self::Unrestricted => VaultError::Open,
        }
    }
}

/// Toma el bloqueo de sesión del almacén `path`, creando su archivo si falta.
pub(crate) fn take_lock(path: &Path) -> Result<File, LockRefusal> {
    let path = path.with_added_extension(LOCK_EXTENSION);
    if let Ok(metadata) = std::fs::symlink_metadata(&path)
        && !metadata.file_type().is_file()
    {
        return Err(LockRefusal::Failed(Failure::Lock {
            reason: "not_regular",
            error: VaultError::Open,
            evidence: None,
        }));
    }
    let mut options = OpenOptions::new();
    options.read(true).write(true).create(true).truncate(false);
    #[cfg(unix)]
    crate::privacy::owner_only(&mut options);
    let file = options.open(&path).map_err(|e| {
        LockRefusal::Failed(Failure::Lock {
            reason: "open",
            error: VaultError::Open,
            evidence: Some(io_code(&e)),
        })
    })?;
    #[cfg(windows)]
    crate::privacy::restrict(&path).map_err(|_| LockRefusal::Unrestricted)?;
    file.try_lock()
        .map_err(|e| LockRefusal::Failed(lock_refused(&e)))?;
    // No borrar el archivo de bloqueo: otra sesión podría conservar su inode abierto.
    Ok(file)
}

/// Por qué no se tomó el bloqueo. Solo el que otra sesión retiene es un
/// almacén «abierto en otra sesión»; un fallo de E/S al pedirlo es un almacén
/// que no se puede abrir.
pub(super) fn lock_refused(error: &TryLockError) -> Failure<'static> {
    match error {
        TryLockError::WouldBlock => Failure::Lock {
            reason: "held",
            error: VaultError::Locked,
            evidence: Some("WouldBlock".into()),
        },
        TryLockError::Error(e) => Failure::Lock {
            reason: "lock",
            error: VaultError::Open,
            evidence: Some(io_code(e)),
        },
    }
}
