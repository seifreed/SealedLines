//! Borrado con un bloqueo de sesión que no se puede tomar: solo el que otra
//! sesión retiene lo impide. Cualquier otro estorbo del bloqueo se anota y el
//! almacén se destruye igual.
use super::*;
use sealedlines_diagnostics::testing::{capture, named};

/// Sustituye el archivo de bloqueo de `store` por una carpeta. Devuelve su ruta.
fn lock_as_a_folder(store: &Path) -> PathBuf {
    let lock = store.with_added_extension("lock");
    std::fs::remove_file(&lock).unwrap();
    std::fs::create_dir(&lock).unwrap();
    lock
}

#[test]
fn wipe_with_a_folder_in_place_of_the_lock_destroys_the_store() {
    let _serial = TEST_LOCK.lock();
    let temp = private_temp();
    let (store, _) = populated(temp.path());
    lock_as_a_folder(&store);
    assert_eq!(destroy_store(&store), Ok(()));
    assert!(names(temp.path()).is_empty());
}

/// Lo que no es del almacén no se toca: la carpeta con contenido ajeno queda,
/// y el borrado lo dice como restos sin material que se abra.
#[test]
fn wipe_with_a_foreign_folder_in_place_of_the_lock_reports_the_residue() {
    let _serial = TEST_LOCK.lock();
    let temp = private_temp();
    let (store, _) = populated(temp.path());
    let lock = lock_as_a_folder(&store);
    std::fs::write(lock.join("ajeno.txt"), "contenido ajeno sintético").unwrap();
    let (result, events) = capture(|| destroy_store(&store));
    assert_eq!(result, Err(VaultError::WipeResidue));
    // El bloqueo no se pudo tomar y la carpeta ajena no se dejó retirar.
    assert_eq!(wipe_steps(&events), ["lock", "remove"]);
    assert_eq!(events.len(), 2, "{events:?}");
    assert_eq!(names(temp.path()), ["source.db.lock"]);
    assert_eq!(
        std::fs::read_to_string(lock.join("ajeno.txt")).unwrap(),
        "contenido ajeno sintético"
    );
}

#[test]
fn log_wipe_without_the_lock_notes_the_step_and_never_a_store_that_does_not_open() {
    let _serial = TEST_LOCK.lock();
    let temp = private_temp();
    let (store, _) = populated(temp.path());
    lock_as_a_folder(&store);
    let (result, events) = capture(|| destroy_store(&store));
    assert_eq!(result, Ok(()));
    assert_eq!(events.len(), 1, "{events:?}");
    let failed = named(&events, "vault.wipe_failed");
    assert_eq!(failed[0]["step"], "lock");
    assert_eq!(failed[0]["level"], "WARN");
    assert_eq!(failed[0]["error_code"], "VAULT_WIPE");
    let all = serde_json::to_string(&events).unwrap();
    assert!(!all.contains("VAULT_OPEN") && !all.contains("source.db"));
}

/// Un archivo de bloqueo que no se deja abrir tampoco protege al almacén.
#[cfg(unix)]
#[test]
fn wipe_with_a_lock_that_cannot_be_opened_destroys_the_store() {
    let _serial = TEST_LOCK.lock();
    require_unprivileged();
    let temp = private_temp();
    let (store, _) = populated(temp.path());
    let lock = store.with_added_extension("lock");
    chmod(&lock, 0o000);
    // La premisa: ese bloqueo no se deja tomar, y no porque otra sesión lo tenga.
    assert!(vault::take_lock(&store).is_err_and(|refusal| !refusal.is_held()));
    let (result, events) = capture(|| destroy_store(&store));
    assert_eq!(result, Ok(()));
    let steps: Vec<&str> = named(&events, "vault.wipe_failed")
        .iter()
        .filter_map(|event| event["step"].as_str())
        .collect();
    assert_eq!(
        steps.iter().filter(|step| **step == "lock").count(),
        1,
        "{events:?}"
    );
    assert!(names(temp.path()).is_empty());
}

/// Si la carpeta no se deja listar, se destruye lo que se conoce por nombre
/// y el borrado se da por incompleto: puede quedar algún temporal.
#[cfg(unix)]
#[test]
fn wipe_of_a_folder_that_cannot_be_listed_still_destroys_the_known_files() {
    let _serial = TEST_LOCK.lock();
    require_unprivileged();
    let temp = private_temp();
    let (store, _) = populated(temp.path());
    chmod(temp.path(), 0o300);
    let (result, events) = capture(|| destroy_store(&store));
    chmod(temp.path(), 0o700);
    assert_eq!(result, Err(VaultError::Wipe));
    assert!(names(temp.path()).is_empty());
    // Ninguna de las dos miradas listó y la carpeta no se pudo sincronizar;
    // por los nombres que faltan sí se pudo preguntar, y no consta nada.
    assert_eq!(wipe_steps(&events), ["enumerate", "enumerate", "dir_sync"]);
    assert_eq!(events.len(), 3, "{events:?}");
}

/// Con la carpeta sin listar, una carpeta vacía en el sitio del bloqueo se
/// reconoce como carpeta y se retira igual que al listar.
#[cfg(unix)]
#[test]
fn wipe_of_a_folder_that_cannot_be_listed_removes_an_empty_folder_by_its_name() {
    let _serial = TEST_LOCK.lock();
    require_unprivileged();
    let temp = private_temp();
    let (store, _) = populated(temp.path());
    lock_as_a_folder(&store);
    chmod(temp.path(), 0o300);
    let (result, events) = capture(|| destroy_store(&store));
    chmod(temp.path(), 0o700);
    assert_eq!(result, Err(VaultError::Wipe));
    assert!(names(temp.path()).is_empty());
    assert_eq!(
        wipe_steps(&events),
        ["enumerate", "lock", "enumerate", "dir_sync"]
    );
}

/// Una carpeta vacía con un nombre del almacén es lo único que hay: también
/// es algo que retirar.
#[test]
fn wipe_removes_an_empty_folder_left_alone_under_a_store_name() {
    let _serial = TEST_LOCK.lock();
    let temp = private_temp();
    let store = temp.path().join("source.db");
    std::fs::create_dir(store.with_added_extension("guard")).unwrap();
    assert_eq!(destroy_store(&store), Ok(()));
    assert!(names(temp.path()).is_empty());
}

/// Pasos de `vault.wipe_failed`, en el orden en que constan.
fn wipe_steps(events: &[serde_json::Value]) -> Vec<&str> {
    named(events, "vault.wipe_failed")
        .iter()
        .filter_map(|event| event["step"].as_str())
        .collect()
}
