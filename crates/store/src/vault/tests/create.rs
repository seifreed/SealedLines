//! Crear un almacén es todo o nada, el bloqueo de sesión distingue otra
//! sesión de un fallo del sistema y la lista no abre expedientes.
use super::{APPROVE, phrase, private_temp, synthetic_source, synthetic_viewer};
use crate::{
    test_support::TEST_LOCK,
    vault::{Mode, Vault, VaultError, lockfile::lock_refused},
};
use sealedlines_app::ports::{CaseEntry, CaseStore as _};
use sealedlines_protocol::test_support::SystemTimed as _;
use std::{fs::TryLockError, io::ErrorKind};

/// Una carpeta donde debe ir el archivo de bloqueo hace fallar la creación
/// después de haber creado el archivo del almacén.
#[test]
fn create_that_fails_halfway_leaves_no_store_and_can_be_repeated() {
    let _serial = TEST_LOCK.lock();
    let temp = private_temp();
    let path = temp.path().join("source.db");
    let obstacle = path.with_added_extension("lock");
    std::fs::create_dir(&obstacle).unwrap();
    assert!(matches!(
        Vault::create(&path, Mode::Source, phrase()),
        Err(VaultError::Open)
    ));
    // No queda un archivo vacío que parezca un almacén.
    assert!(!path.exists());
    assert!(matches!(
        Vault::create(&path, Mode::Source, phrase()),
        Err(VaultError::Open)
    ));
    // Retirado el obstáculo, el mismo almacén se crea y se vuelve a abrir.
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
/// sesión»; un fallo de E/S al tomarlo es un almacén que no se puede abrir.
#[test]
fn lock_io_failure_is_not_reported_as_another_session() {
    let held = lock_refused(&TryLockError::WouldBlock);
    assert_eq!(held.error(), VaultError::Locked);
    for kind in [
        ErrorKind::PermissionDenied,
        ErrorKind::Unsupported,
        ErrorKind::Other,
    ] {
        let failed = lock_refused(&TryLockError::Error(kind.into()));
        assert_eq!(failed.error(), VaultError::Open, "{kind:?}");
    }
}

/// La lista sale de las columnas del almacén: no restaura ni verifica ningún
/// expediente para enseñar su etiqueta.
#[test]
fn list_gives_labels_without_restoring_the_cases() {
    let _serial = TEST_LOCK.lock();
    let temp = private_temp();
    let mut vault = Vault::create(&temp.path().join("source.db"), Mode::Source, phrase()).unwrap();
    let mut case = synthetic_source();
    case.decide_now(case.preview_initial_now(&[2]).unwrap(), APPROVE)
        .unwrap();
    vault.save_source(&case, None).unwrap();
    let listed = [CaseEntry {
        id: case.receipt_id().to_owned(),
        label: Some(case.recipient_label().to_owned()),
    }];
    assert_eq!(vault.list_cases(0).unwrap(), listed);
    assert!(vault.label_in_use(case.recipient_label()).unwrap());
    assert!(!vault.label_in_use("Otro destino ficticio").unwrap());
    // Con el estado guardado ilegible el expediente no se abre, pero la
    // lista no lo ha necesitado.
    vault
        .connection
        .execute("UPDATE cases SET state=x'00'", [])
        .unwrap();
    assert!(vault.load_source(case.receipt_id()).is_err());
    assert_eq!(vault.list_cases(0).unwrap(), listed);

    // El lector no conoce ningún nombre: sus expedientes no llevan etiqueta.
    let mut viewer = Vault::create(&temp.path().join("viewer.db"), Mode::Viewer, phrase()).unwrap();
    let received = synthetic_viewer();
    viewer.save_viewer(&received, None).unwrap();
    assert_eq!(
        viewer.list_cases(0).unwrap(),
        [CaseEntry {
            id: received.receipt_id().to_owned(),
            label: None,
        }]
    );
}
