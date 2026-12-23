//! Borrado que el sistema no deja terminar: se dice y nunca parece un borrado limpio.
use super::*;

#[test]
fn wipe_that_cannot_overwrite_is_reported_and_leaves_the_store_intact() {
    let _serial = TEST_LOCK.lock();
    if skipped_as_root() {
        return;
    }
    let temp = private_temp();
    let (store, id) = populated(temp.path());
    let before = std::fs::read(&store).unwrap();
    chmod(&store, 0o400);
    chmod(temp.path(), 0o500);
    assert_eq!(destroy_store(&store), Err(VaultError::Wipe));
    chmod(temp.path(), 0o700);
    chmod(&store, 0o600);
    assert_eq!(std::fs::read(&store).unwrap(), before);
    let vault = Vault::unlock(&store, Mode::Source, phrase(REAL)).unwrap();
    assert!(vault.load_source(&id).is_ok());
    vault.lock();
}

#[test]
fn wipe_that_cannot_remove_destroys_the_content_and_reports_the_residue() {
    let _serial = TEST_LOCK.lock();
    if skipped_as_root() {
        return;
    }
    let temp = private_temp();
    let (store, _) = populated(temp.path());
    let size = std::fs::metadata(&store).unwrap().len();
    chmod(temp.path(), 0o500);
    assert_eq!(destroy_store(&store), Err(VaultError::WipeResidue));
    chmod(temp.path(), 0o700);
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
        Vault::unlock(&store, Mode::Source, phrase(REAL)).err(),
        Some(VaultError::Open)
    );
}

#[test]
fn wipe_repeated_once_the_folder_is_accessible_leaves_no_residue() {
    let _serial = TEST_LOCK.lock();
    if skipped_as_root() {
        return;
    }
    let temp = private_temp();
    let (store, _) = populated(temp.path());
    destroy_in_read_only_folder(&store).unwrap_err();
    // Al repetirlo con la carpeta accesible no queda nada.
    assert_eq!(destroy_store(&store), Ok(()));
    assert!(names(temp.path()).is_empty());
}
