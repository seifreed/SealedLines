//! La lista de expedientes sale de las columnas del almacén: no restaura ni
//! verifica ningún expediente para enseñar su etiqueta.
use super::*;
use sealedlines_app::ports::CaseEntry;

/// Almacén de la fuente con un expediente emitido y guardado.
fn labelled_source() -> (tempfile::TempDir, SourceVault, SourceCase) {
    let (temp, _path, mut vault) = source_vault();
    let mut case = synthetic_source();
    case.decide_now(case.preview_initial_now(&[2]).unwrap(), APPROVE)
        .unwrap();
    vault.save_source(&case, None).unwrap();
    (temp, vault, case)
}
/// Lo que la lista debe decir de ese expediente.
fn entry_of(case: &SourceCase) -> [CaseEntry; 1] {
    [CaseEntry {
        id: case.receipt_id().to_owned(),
        label: Some(case.recipient_label().to_owned()),
    }]
}

#[test]
fn list_of_a_source_store_gives_each_case_with_its_label() {
    let _serial = TEST_LOCK.lock();
    let (_temp, vault, case) = labelled_source();
    let listed = entry_of(&case);
    assert_eq!(vault.list_cases(0).unwrap(), listed);
}

#[test]
fn label_in_use_tells_a_stored_label_from_any_other() {
    let _serial = TEST_LOCK.lock();
    let (_temp, vault, case) = labelled_source();
    assert!(vault.label_in_use(case.recipient_label()).unwrap());
    assert!(!vault.label_in_use("Otro destino ficticio").unwrap());
}

/// Con el estado guardado ilegible el expediente no se abre, pero la lista
/// no lo ha necesitado.
#[test]
fn list_gives_labels_without_restoring_the_cases() {
    let _serial = TEST_LOCK.lock();
    let (_temp, vault, case) = labelled_source();
    let listed = entry_of(&case);
    vault
        .connection
        .execute("UPDATE cases SET state=x'00'", [])
        .unwrap();
    assert!(matches!(
        vault.load_source(case.receipt_id()),
        Err(VaultError::Open)
    ));
    assert_eq!(vault.list_cases(0).unwrap(), listed);
}

/// El lector no conoce ningún nombre: sus expedientes no llevan etiqueta.
#[test]
fn list_of_a_viewer_store_gives_its_cases_without_label() {
    let _serial = TEST_LOCK.lock();
    let temp = private_temp();
    let mut viewer = ViewerVault::create(&temp.path().join("viewer.db"), phrase()).unwrap();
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

/// Una página más allá de lo que se puede numerar está vacía, como cualquier
/// otra detrás del último expediente: no es un fallo del almacén.
#[test]
fn list_of_a_page_beyond_any_case_is_empty() {
    let _serial = TEST_LOCK.lock();
    let (_temp, vault, _case) = labelled_source();
    assert_eq!(vault.list_cases(1).unwrap(), []);
    assert_eq!(vault.list_cases(usize::MAX).unwrap(), []);
}
