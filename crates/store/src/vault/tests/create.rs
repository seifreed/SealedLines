//! Crear un almacén es todo o nada y el bloqueo de sesión distingue otra
//! sesión de un fallo del sistema.
use super::{capture, named, phrase, phrase_of, private_temp};
use crate::{
    test_support::TEST_LOCK,
    vault::{Mode, SourceVault, VaultError, lockfile::lock_refused},
};
use std::{fs::TryLockError, io::ErrorKind, path::PathBuf};

/// Una carpeta donde debe ir el archivo de bloqueo hace fallar la creación
/// antes de crear el archivo del almacén.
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
        SourceVault::create(&path, phrase()),
        Err(VaultError::Open)
    ));
    // No queda nada con el nombre del almacén: ni archivo ni marca.
    assert!(!path.exists());
    assert!(!path.with_added_extension("unfinished").exists());
}

#[test]
fn create_that_fails_halfway_fails_the_same_way_when_repeated() {
    let _serial = TEST_LOCK.lock();
    let (_temp, path, _obstacle) = obstructed();
    SourceVault::create(&path, phrase()).err().unwrap();
    assert!(matches!(
        SourceVault::create(&path, phrase()),
        Err(VaultError::Open)
    ));
}

/// Retirado el obstáculo, el mismo almacén se crea y se vuelve a abrir.
#[test]
fn create_once_the_obstacle_is_gone_makes_a_store_that_reopens() {
    let _serial = TEST_LOCK.lock();
    let (_temp, path, obstacle) = obstructed();
    SourceVault::create(&path, phrase()).err().unwrap();
    std::fs::remove_dir(&obstacle).unwrap();
    let vault = SourceVault::create(&path, phrase()).unwrap();
    assert_eq!(vault.mode(), Mode::Source);
    vault.lock();
    SourceVault::unlock(&path, phrase()).unwrap();
}

/// Lo que ya existía no es de quien intenta crear: nunca se retira.
#[test]
fn create_over_an_existing_store_never_removes_it() {
    let _serial = TEST_LOCK.lock();
    let temp = private_temp();
    let path = temp.path().join("source.db");
    SourceVault::create(&path, phrase()).unwrap().lock();
    let before = std::fs::read(&path).unwrap();
    assert!(matches!(
        SourceVault::create(&path, phrase()),
        Err(VaultError::Exists)
    ));
    assert_eq!(std::fs::read(&path).unwrap(), before);
    SourceVault::unlock(&path, phrase()).unwrap();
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
        let (_, events) = capture(|| failed.reported());
        assert_eq!(events.len(), 1, "{events:?}");
        assert_eq!(events[0]["event_name"], "vault.lock_contention");
        assert_eq!(events[0]["reason"], "lock");
        assert_eq!(events[0]["error_type"], format!("{kind:?}"));
    }
}

/// Lo que ocupa el sitio del archivo de bloqueo sin ser un archivo, o un
/// archivo de bloqueo que no se deja abrir, impiden abrir el almacén, y
/// consta cuál de las dos cosas fue.
#[test]
fn lock_that_is_not_a_file_or_cannot_be_opened_says_which() {
    let _serial = TEST_LOCK.lock();
    let temp = private_temp();
    let path = temp.path().join("source.db");
    SourceVault::create(&path, phrase()).unwrap();
    let lock = path.with_added_extension("lock");
    let refused = |reason: &str| {
        let (result, events) = capture(|| SourceVault::unlock(&path, phrase()).map(|_| ()));
        assert_eq!(result, Err(VaultError::Open), "{reason}");
        let noted = named(&events, "vault.lock_contention");
        assert_eq!(noted.len(), 1, "{events:?}");
        assert_eq!(noted[0]["reason"], reason);
        noted[0].clone()
    };
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&lock, std::fs::Permissions::from_mode(0o000)).unwrap();
        // La premisa: quien ejecuta la prueba no puede abrirlo.
        assert!(std::fs::File::open(&lock).is_err());
        assert_eq!(refused("open")["error_type"], "PermissionDenied");
        std::fs::set_permissions(&lock, std::fs::Permissions::from_mode(0o600)).unwrap();
    }
    std::fs::remove_file(&lock).unwrap();
    std::fs::create_dir(&lock).unwrap();
    assert!(refused("not_regular").get("error_type").is_none());
}

/// Lo que deja un proceso que muere mientras crea el almacén: la marca de
/// creación y, según dónde lo sorprenda, nada más, un archivo vacío, uno a
/// medias con su diario, o el almacén ya completo a falta de retirar la marca.
fn interrupted(leftover: Option<&[u8]>) -> (tempfile::TempDir, PathBuf) {
    let temp = private_temp();
    let path = temp.path().join("source.db");
    std::fs::write(path.with_added_extension("unfinished"), b"").unwrap();
    if let Some(bytes) = leftover {
        std::fs::write(&path, bytes).unwrap();
        std::fs::write(temp.path().join("source.db-journal"), bytes).unwrap();
    }
    (temp, path)
}

/// Auditoría 8, menor 13: una creación interrumpida no deja nada que pase
/// por un almacén. Antes el archivo vacío o a medias contaba como creado, no
/// se abría con ninguna frase y ya no dejaba crearlo: solo se salía con el
/// borrado de pánico.
#[test]
fn store_left_unfinished_by_a_killed_process_does_not_count_as_a_store() {
    for leftover in [None, Some(&b""[..]), Some(&b"almacen a medias"[..])] {
        let (_temp, path) = interrupted(leftover);
        assert!(!crate::vault::store_exists(&path), "{leftover:?}");
    }
}

/// Y abrirlo, si alguien lo intenta, dice que no es un almacén terminado en
/// vez de probar la frase contra un archivo a medias.
#[test]
fn store_left_unfinished_is_refused_when_opened() {
    let _serial = TEST_LOCK.lock();
    let (_temp, path) = interrupted(Some(b"almacen a medias"));
    let (result, events) = capture(|| SourceVault::unlock(&path, phrase()).map(|_| ()));
    assert_eq!(result, Err(VaultError::Open));
    let refused = named(&events, "vault.open_rejected");
    assert_eq!(refused.len(), 1);
    assert_eq!(refused[0]["reason"], "unfinished");
}

/// La siguiente creación sustituye lo que quedó a medias: el almacén se
/// crea, la marca desaparece y se vuelve a abrir con su frase.
#[test]
fn create_replaces_what_a_killed_process_left_unfinished() {
    let _serial = TEST_LOCK.lock();
    for leftover in [None, Some(&b""[..]), Some(&b"almacen a medias"[..])] {
        let (temp, path) = interrupted(leftover);
        SourceVault::create(&path, phrase()).unwrap().lock();
        assert!(crate::vault::store_exists(&path), "{leftover:?}");
        assert!(!path.with_added_extension("unfinished").exists());
        assert!(!temp.path().join("source.db-journal").exists());
        SourceVault::unlock(&path, phrase()).unwrap().lock();
    }
}

/// El proceso muere con el almacén ya completo y la marca aún sin retirar:
/// nadie llegó a recibirlo, así que también se sustituye, y con otra frase.
#[test]
fn create_replaces_a_complete_store_whose_creation_never_returned() {
    let _serial = TEST_LOCK.lock();
    let temp = private_temp();
    let path = temp.path().join("source.db");
    SourceVault::create(&path, phrase()).unwrap().lock();
    std::fs::write(path.with_added_extension("unfinished"), b"").unwrap();
    assert!(!crate::vault::store_exists(&path));
    let other = phrase_of("otra frase sintética para crear de nuevo");
    SourceVault::create(&path, other).unwrap().lock();
    assert_eq!(
        SourceVault::unlock(&path, phrase()).err(),
        Some(VaultError::Open)
    );
    let other = phrase_of("otra frase sintética para crear de nuevo");
    SourceVault::unlock(&path, other).unwrap().lock();
}

/// Creado el almacén no queda marca: en la carpeta solo están el almacén y
/// su bloqueo.
#[test]
fn created_store_leaves_no_creation_mark() {
    let _serial = TEST_LOCK.lock();
    let temp = private_temp();
    let path = temp.path().join("source.db");
    SourceVault::create(&path, phrase()).unwrap().lock();
    let mut names: Vec<_> = std::fs::read_dir(temp.path())
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    assert_eq!(names, ["source.db", "source.db.lock"]);
}

/// El borrado de pánico se lleva también lo que dejó una creación a medias.
#[test]
fn wipe_removes_what_a_killed_creation_left() {
    let _serial = TEST_LOCK.lock();
    let (temp, path) = interrupted(Some(b"almacen a medias"));
    assert_eq!(crate::duress::destroy_store(&path), Ok(()));
    assert_eq!(std::fs::read_dir(temp.path()).unwrap().count(), 0);
}
