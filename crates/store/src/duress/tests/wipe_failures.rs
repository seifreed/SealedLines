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
    // No se listó; por ninguno de los siete nombres se pudo preguntar; el
    // bloqueo no se dejó tomar; la segunda mirada tampoco listó; ninguno se
    // dejó eliminar, sin intentar sobrescribir lo que no se sabe qué es; y
    // la carpeta no se pudo sincronizar.
    let mut expected = vec!["enumerate"];
    expected.extend(["inspect"; 7]);
    expected.extend(["lock", "enumerate"]);
    expected.extend(["remove"; 7]);
    expected.push("dir_sync");
    assert_eq!(steps(&events), expected);
    assert_eq!(events.len(), expected.len(), "{events:?}");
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

/// Pasos de `vault.wipe_failed`, en el orden en que constan.
fn steps(events: &[serde_json::Value]) -> Vec<&str> {
    named(events, "vault.wipe_failed")
        .iter()
        .filter_map(|event| event["step"].as_str())
        .collect()
}

/// Una ruta sin carpeta ni nombre no es un almacén: no hay nada que mirar,
/// y eso no es un borrado limpio.
#[test]
fn wipe_of_a_path_that_names_no_file_is_refused_and_noted() {
    let _serial = TEST_LOCK.lock();
    let (result, events) = capture(|| destroy_store(Path::new("/")));
    assert_eq!(result, Err(VaultError::Wipe));
    assert_eq!(steps(&events), ["path"]);
    assert_eq!(events.len(), 1, "{events:?}");
}

/// Una carpeta sin nada del almacén no se toca: tampoco se intenta crear
/// en ella un bloqueo, que en una carpeta de solo lectura dejaría un aviso.
#[test]
fn wipe_of_an_empty_folder_takes_no_lock_and_notes_nothing() {
    let _serial = TEST_LOCK.lock();
    require_unprivileged();
    let temp = private_temp();
    chmod(temp.path(), 0o500);
    let (result, events) = capture(|| destroy_store(&temp.path().join("source.db")));
    chmod(temp.path(), 0o700);
    assert_eq!(result, Ok(()));
    assert!(events.is_empty(), "{events:?}");
}

/// El almacén que no se deja sobrescribir pero sí eliminar desaparece: el
/// paso que falló consta, y no queda nada.
#[test]
fn wipe_that_cannot_overwrite_but_can_remove_notes_the_step_and_leaves_nothing() {
    let _serial = TEST_LOCK.lock();
    require_unprivileged();
    let temp = private_temp();
    let (store, _) = populated(temp.path());
    chmod(&store, 0o400);
    let (result, events) = capture(|| destroy_store(&store));
    assert_eq!(result, Ok(()));
    assert_eq!(steps(&events), ["overwrite"]);
    assert_eq!(events[0]["error_type"], "PermissionDenied");
    assert!(names(temp.path()).is_empty());
}

/// Un enlace con un nombre del almacén se retira sin seguirlo ni intentar
/// sobrescribirlo: lo que hay al otro lado es ajeno y queda como estaba.
#[test]
fn wipe_removes_a_link_without_touching_what_it_points_to() {
    let _serial = TEST_LOCK.lock();
    let temp = private_temp();
    let outside = private_temp();
    let foreign = outside.path().join("ajeno.txt");
    std::fs::write(&foreign, b"contenido ajeno").unwrap();
    let (store, _) = populated(temp.path());
    std::os::unix::fs::symlink(&foreign, temp.path().join("source.db-wal")).unwrap();
    let (result, events) = capture(|| destroy_store(&store));
    assert_eq!(result, Ok(()));
    assert!(events.is_empty(), "{events:?}");
    assert!(names(temp.path()).is_empty());
    assert_eq!(std::fs::read(&foreign).unwrap(), b"contenido ajeno");
}

/// Un enlace que no se deja retirar cuenta como restos, no como material
/// que pueda abrirse: no es del almacén.
#[test]
fn link_that_cannot_be_removed_is_residue_and_not_live_content() {
    let _serial = TEST_LOCK.lock();
    require_unprivileged();
    let temp = private_temp();
    let link = temp.path().join("source.db");
    std::os::unix::fs::symlink(temp.path().join("ausente"), &link).unwrap();
    assert_eq!(
        destroy_in_read_only_folder(&link),
        Err(VaultError::WipeResidue)
    );
    assert!(std::fs::symlink_metadata(&link).is_ok());
}
