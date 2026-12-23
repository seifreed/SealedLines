//! Crear un almacén es todo o nada y el bloqueo de sesión distingue otra
//! sesión de un fallo del sistema.
use super::{phrase, private_temp};
use crate::{
    test_support::TEST_LOCK,
    vault::{Mode, Vault, VaultError, lockfile::lock_refused},
};
use sealedlines_app::ports::CaseStore as _;
use std::{fs::TryLockError, io::ErrorKind, path::PathBuf};

/// Una carpeta donde debe ir el archivo de bloqueo hace fallar la creación
/// después de haber creado el archivo del almacén.
fn obstructed() -> (tempfile::TempDir, PathBuf, PathBuf) {
    let temp = private_temp();
    let path = temp.path().join("source.db");
    let obstacle = path.with_added_extension("lock");
    std::fs::create_dir(&obstacle).unwrap();
    (temp, path, obstacle)
}

#[test]
fn create_that_fails_halfway_leaves_no_file_that_looks_like_a_store() {
    let _serial = TEST_LOCK.lock();
    let (_temp, path, _obstacle) = obstructed();
    assert!(matches!(
        Vault::create(&path, Mode::Source, phrase()),
        Err(VaultError::Open)
    ));
    // No queda un archivo vacío que parezca un almacén.
    assert!(!path.exists());
}

#[test]
fn create_that_fails_halfway_fails_the_same_way_when_repeated() {
    let _serial = TEST_LOCK.lock();
    let (_temp, path, _obstacle) = obstructed();
    Vault::create(&path, Mode::Source, phrase()).err().unwrap();
    assert!(matches!(
        Vault::create(&path, Mode::Source, phrase()),
        Err(VaultError::Open)
    ));
}

/// Retirado el obstáculo, el mismo almacén se crea y se vuelve a abrir.
#[test]
fn create_once_the_obstacle_is_gone_makes_a_store_that_reopens() {
    let _serial = TEST_LOCK.lock();
    let (_temp, path, obstacle) = obstructed();
    Vault::create(&path, Mode::Source, phrase()).err().unwrap();
    std::fs::remove_dir(&obstacle).unwrap();
    let vault = Vault::create(&path, Mode::Source, phrase()).unwrap();
    assert_eq!(vault.mode(), Mode::Source);
    vault.lock();
    Vault::unlock(&path, Mode::Source, phrase()).unwrap();
}

/// Lo que ya existía no es de quien intenta crear: nunca se retira.
#[test]
fn create_over_an_existing_store_never_removes_it() {
    let _serial = TEST_LOCK.lock();
    let temp = private_temp();
    let path = temp.path().join("source.db");
    Vault::create(&path, Mode::Source, phrase()).unwrap().lock();
    let before = std::fs::read(&path).unwrap();
    assert!(matches!(
        Vault::create(&path, Mode::Source, phrase()),
        Err(VaultError::Exists)
    ));
    assert_eq!(std::fs::read(&path).unwrap(), before);
    Vault::unlock(&path, Mode::Source, phrase()).unwrap();
}

/// Solo un bloqueo que otra sesión retiene se presenta como «abierto en otra
/// sesión».
#[test]
fn lock_held_by_another_session_is_reported_as_locked() {
    let held = lock_refused(&TryLockError::WouldBlock);
    assert_eq!(held.error(), VaultError::Locked);
}

/// Un fallo de E/S al tomar el bloqueo es un almacén que no se puede abrir.
#[test]
fn lock_io_failure_is_not_reported_as_another_session() {
    for kind in [
        ErrorKind::PermissionDenied,
        ErrorKind::Unsupported,
        ErrorKind::Other,
    ] {
        let failed = lock_refused(&TryLockError::Error(kind.into()));
        assert_eq!(failed.error(), VaultError::Open, "{kind:?}");
    }
}
