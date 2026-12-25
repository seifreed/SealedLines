//! Borrado que el sistema no deja terminar: se dice y nunca parece un borrado limpio.
use super::*;
use sealedlines_diagnostics::testing::{capture, named};

#[test]
fn wipe_that_cannot_overwrite_is_reported_and_leaves_the_store_intact() {
    let _serial = TEST_LOCK.lock();
    require_unprivileged();
    let temp = private_temp();
    let (store, id) = populated(temp.path());
    let before = std::fs::read(&store).unwrap();
    chmod(&store, 0o400);
    chmod(temp.path(), 0o500);
    let result = destroy_store(&store);
    // Antes de afirmar nada: si la prueba falla, la carpeta temporal debe
    // poder retirarse.
    chmod(temp.path(), 0o700);
    chmod(&store, 0o600);
    assert_eq!(result, Err(VaultError::Wipe));
    assert_eq!(std::fs::read(&store).unwrap(), before);
    let vault = SourceVault::unlock(&store, phrase(REAL)).unwrap();
    assert!(vault.load_source(&id).is_ok());
    vault.lock();
}

#[test]
fn wipe_that_cannot_remove_destroys_the_content_and_reports_the_residue() {
    let _serial = TEST_LOCK.lock();
    require_unprivileged();
    let temp = private_temp();
    let (store, _) = populated(temp.path());
    let size = std::fs::metadata(&store).unwrap().len();
    assert_eq!(
        destroy_in_read_only_folder(&store),
        Err(VaultError::WipeResidue)
    );
    assert_eq!(
        names(temp.path()),
        ["source.db", "source.db.guard", "source.db.lock"]
    );
    for name in names(temp.path()) {
        let bytes = std::fs::read(temp.path().join(name)).unwrap();
        assert!(bytes.iter().all(|b| *b == 0));
    }
    assert_eq!(std::fs::metadata(&store).unwrap().len(), size);
    assert_eq!(
        SourceVault::unlock(&store, phrase(REAL)).err(),
        Some(VaultError::Open)
    );
}

#[test]
fn wipe_repeated_once_the_folder_is_accessible_leaves_no_residue() {
    let _serial = TEST_LOCK.lock();
    require_unprivileged();
    let temp = private_temp();
    let (store, _) = populated(temp.path());
    destroy_in_read_only_folder(&store).unwrap_err();
    // Al repetirlo con la carpeta accesible no queda nada.
    assert_eq!(destroy_store(&store), Ok(()));
    assert!(names(temp.path()).is_empty());
}

/// Auditoría 7, hallazgo 3: una carpeta que no se deja listar ni consultar
/// no es una carpeta vacía. El borrado no pudo comprobar nada: no es un
/// éxito, y el almacén sigue ahí.
#[test]
fn wipe_that_cannot_look_into_the_folder_is_not_a_success() {
    let _serial = TEST_LOCK.lock();
    require_unprivileged();
    let temp = private_temp();
    let (store, id) = populated(temp.path());
    chmod(temp.path(), 0o000);
    let (result, events) = capture(|| destroy_store(&store));
    chmod(temp.path(), 0o700);
    assert_eq!(result, Err(VaultError::Wipe));
    assert!(!named(&events, "vault.wipe_failed").is_empty());
    let vault = SourceVault::unlock(&store, phrase(REAL)).unwrap();
    assert!(vault.load_source(&id).is_ok());
    vault.lock();
}

/// Lo mismo sin depender de permisos (también como administrador): la ruta
/// de la carpeta es un enlace que se apunta a sí mismo, así que ni se lista
/// ni se puede preguntar por ningún archivo.
#[test]
fn wipe_through_a_folder_that_cannot_be_resolved_is_not_a_success() {
    let _serial = TEST_LOCK.lock();
    let temp = private_temp();
    let folder = temp.path().join("bucle");
    std::os::unix::fs::symlink(&folder, &folder).unwrap();
    assert_eq!(
        destroy_store(&folder.join("source.db")),
        Err(VaultError::Wipe)
    );
}

/// Donde tendría que estar la carpeta de datos hay un archivo: dentro no
/// puede haber ningún almacén, igual que si la carpeta no existiera.
#[test]
fn wipe_below_a_regular_file_has_nothing_to_do() {
    let _serial = TEST_LOCK.lock();
    let temp = private_temp();
    let file = temp.path().join("archivo");
    std::fs::write(&file, b"sintetico").unwrap();
    assert_eq!(destroy_store(&file.join("source.db")), Ok(()));
}
