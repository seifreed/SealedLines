//! Borrado de pánico: qué retira, qué deja y cuándo se niega.
use super::*;

/// Almacén de fuente poblado con los restos que SQLite puede dejar tras un
/// corte y un temporal de la guarda, junto a un almacén del lector.
fn store_with_leftovers_beside_a_viewer(root: &Path) -> (PathBuf, PathBuf) {
    let (store, _) = populated(root);
    let viewer = empty_viewer(root);
    for suffix in ["-journal", "-wal", "-shm", ".guard.resto"] {
        let mut name = store.clone().into_os_string();
        name.push(suffix);
        std::fs::write(name, b"RESTO_SINTETICO").unwrap();
    }
    (store, viewer)
}

#[test]
fn panic_wipe_removes_the_store_and_its_companions_and_leaves_the_other_mode() {
    let _serial = TEST_LOCK.lock();
    let temp = private_temp();
    let (store, viewer) = store_with_leftovers_beside_a_viewer(temp.path());
    let viewer_before = std::fs::read(&viewer).unwrap();
    assert_eq!(names(temp.path()).len(), 10);

    assert_eq!(destroy_store(&store), Ok(()));
    assert_eq!(
        names(temp.path()),
        ["viewer.db", "viewer.db.guard", "viewer.db.lock"]
    );
    assert_eq!(std::fs::read(&viewer).unwrap(), viewer_before);
}

#[test]
fn panic_wipe_leaves_the_old_phrase_unable_to_open() {
    let _serial = TEST_LOCK.lock();
    let temp = private_temp();
    let (store, _) = store_with_leftovers_beside_a_viewer(temp.path());
    destroy_store(&store).unwrap();
    assert_eq!(
        Vault::unlock(&store, Mode::Source, phrase(REAL)).err(),
        Some(VaultError::Open)
    );
}

#[test]
fn panic_wipe_repeated_does_not_fail_and_the_other_mode_still_opens() {
    let _serial = TEST_LOCK.lock();
    let temp = private_temp();
    let (store, viewer) = store_with_leftovers_beside_a_viewer(temp.path());
    destroy_store(&store).unwrap();
    // Repetirlo no falla y el otro modo sigue abriéndose.
    assert_eq!(destroy_store(&store), Ok(()));
    Vault::unlock(&viewer, Mode::Viewer, phrase(REAL))
        .unwrap()
        .lock();
}

#[test]
fn panic_wipe_leaves_room_to_create_the_store_again_with_any_phrase() {
    let _serial = TEST_LOCK.lock();
    let temp = private_temp();
    let (store, _) = store_with_leftovers_beside_a_viewer(temp.path());
    destroy_store(&store).unwrap();
    // Como recién instalado: se puede crear de nuevo con cualquier frase.
    let vault = Vault::create(&store, Mode::Source, phrase(WRONG)).unwrap();
    assert!(vault.list_cases(0).unwrap().is_empty());
}

#[test]
fn panic_wipe_without_data_folder_has_nothing_to_do() {
    let _serial = TEST_LOCK.lock();
    let temp = private_temp();
    assert_eq!(
        destroy_store(&temp.path().join("ausente").join("source.db")),
        Ok(())
    );
}

#[test]
fn wipe_of_a_store_open_in_another_session_is_refused_and_touches_nothing() {
    let _serial = TEST_LOCK.lock();
    let temp = private_temp();
    let (store, id) = populated(temp.path());
    let before = std::fs::read(&store).unwrap();
    let open = Vault::unlock(&store, Mode::Source, phrase(REAL)).unwrap();
    assert_eq!(destroy_store(&store), Err(VaultError::Locked));
    assert_eq!(std::fs::read(&store).unwrap(), before);
    assert!(open.load_source(&id).is_ok());
}

#[test]
fn wipe_after_the_other_session_closes_leaves_nothing() {
    let _serial = TEST_LOCK.lock();
    let temp = private_temp();
    let (store, _) = populated(temp.path());
    let open = Vault::unlock(&store, Mode::Source, phrase(REAL)).unwrap();
    destroy_store(&store).unwrap_err();
    open.lock();
    assert_eq!(destroy_store(&store), Ok(()));
    assert!(names(temp.path()).is_empty());
}
