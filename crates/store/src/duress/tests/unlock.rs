//! Desbloqueo con una frase de coacción fijada: qué hace cada frase.
use super::*;

/// Los dos modos creados, con la frase de coacción fijada en el de la fuente.
fn both_modes_with_duress(root: &Path) -> (PathBuf, String) {
    let (store, id) = populated(root);
    empty_viewer(root);
    set_duress(&store);
    (store, id)
}
/// Un desbloqueo con la frase de coacción, ya cerrado.
fn unlock_under_duress(root: &Path) {
    unlock(root, Mode::Source, phrase(DURESS)).unwrap().lock();
}
/// Expediente de una línea emitido después de la coacción.
fn later_case() -> sealedlines_protocol::SourceCase {
    let mut case = issue_v1(
        vec![FrozenLine {
            alias: "A".into(),
            text: "Mensaje ficticio posterior".into(),
        }],
        "Destino ficticio".into(),
    )
    .unwrap();
    case.decide_now(case.preview_initial_now(&[1]).unwrap(), APPROVE_ALL)
        .unwrap();
    case
}

#[test]
fn duress_phrase_opens_an_empty_store_of_the_same_mode() {
    let _serial = TEST_LOCK.lock();
    let temp = private_temp();
    let root = temp.path();
    let (_, id) = both_modes_with_duress(root);
    let mut vault = unlock(root, Mode::Source, phrase(DURESS)).unwrap();
    assert_eq!(vault.mode(), Mode::Source);
    assert!(source(&mut vault).list_cases(0).unwrap().is_empty());
    assert!(source(&mut vault).load_source(&id).is_err());
}

#[test]
fn duress_phrase_leaves_the_other_mode_as_never_created() {
    let _serial = TEST_LOCK.lock();
    let temp = private_temp();
    let root = temp.path();
    both_modes_with_duress(root);
    unlock_under_duress(root);
    // El otro modo queda como si nunca se hubiera creado.
    assert_eq!(
        names(root),
        ["source.db", "source.db.guard", "source.db.lock"]
    );
}

#[test]
fn duress_phrase_leaves_no_stored_text_in_the_new_store() {
    let _serial = TEST_LOCK.lock();
    let temp = private_temp();
    let root = temp.path();
    let (store, _) = both_modes_with_duress(root);
    unlock_under_duress(root);
    let bytes = std::fs::read(&store).unwrap();
    assert!(
        !bytes
            .windows(b"MARCADOR_PRIVADO_BORRADO".len())
            .any(|w| w == b"MARCADOR_PRIVADO_BORRADO")
    );
}

#[test]
fn real_phrase_after_the_duress_phrase_was_used_opens_nothing() {
    let _serial = TEST_LOCK.lock();
    let temp = private_temp();
    let root = temp.path();
    both_modes_with_duress(root);
    unlock_under_duress(root);
    assert_eq!(
        unlock(root, Mode::Source, phrase(REAL)).err(),
        Some(VaultError::Open)
    );
}

/// La frase de coacción es ahora la frase corriente del almacén nuevo y no
/// vuelve a destruir.
#[test]
fn duress_phrase_used_becomes_the_ordinary_phrase_and_destroys_nothing_again() {
    let _serial = TEST_LOCK.lock();
    let temp = private_temp();
    let root = temp.path();
    let (store, _) = both_modes_with_duress(root);
    unlock_under_duress(root);
    assert!(!vault::phrase_opens(&guard_path(&store), DURESS));
    let mut vault = unlock(root, Mode::Source, phrase(DURESS)).unwrap();
    source(&mut vault).save_source(&later_case(), None).unwrap();
    vault.lock();
    let mut vault = unlock(root, Mode::Source, phrase(DURESS)).unwrap();
    assert_eq!(source(&mut vault).list_cases(0).unwrap().len(), 1);
}

#[test]
fn wrong_phrase_with_a_duress_phrase_set_is_refused_and_changes_nothing() {
    let _serial = TEST_LOCK.lock();
    let temp = private_temp();
    let root = temp.path();
    let (store, _) = populated(root);
    set_duress(&store);
    let before = std::fs::read(&store).unwrap();
    let guard = std::fs::read(guard_path(&store)).unwrap();
    assert_eq!(
        unlock(root, Mode::Source, phrase(WRONG)).err(),
        Some(VaultError::Open)
    );
    assert_eq!(std::fs::read(&store).unwrap(), before);
    assert_eq!(std::fs::read(guard_path(&store)).unwrap(), guard);
}

#[test]
fn real_phrase_for_a_mode_never_created_is_refused_and_changes_nothing() {
    let _serial = TEST_LOCK.lock();
    let temp = private_temp();
    let root = temp.path();
    let (store, _) = populated(root);
    set_duress(&store);
    let before = std::fs::read(&store).unwrap();
    let guard = std::fs::read(guard_path(&store)).unwrap();
    // No hay nada que abrir y, sin la frase repetida, tampoco se crea.
    assert_eq!(
        open(root, Mode::Viewer, phrase(REAL)).err(),
        Some(AppError::Unconfirmed(Confirmation::NewPhrase))
    );
    assert!(!root.join(store_name(Mode::Viewer)).exists());
    assert_eq!(std::fs::read(&store).unwrap(), before);
    assert_eq!(std::fs::read(guard_path(&store)).unwrap(), guard);
}

#[test]
fn real_phrase_with_a_duress_phrase_set_opens_the_cases_every_time() {
    let _serial = TEST_LOCK.lock();
    let temp = private_temp();
    let root = temp.path();
    let (store, id) = populated(root);
    set_duress(&store);
    for _ in 0..2 {
        let mut vault = unlock(root, Mode::Source, phrase(REAL)).unwrap();
        assert_eq!(ids(source(&mut vault)), std::slice::from_ref(&id));
        assert!(source(&mut vault).load_source(&id).is_ok());
        vault.lock();
    }
}

#[test]
fn real_phrase_unlock_leaves_the_guard_record_as_it_was() {
    let _serial = TEST_LOCK.lock();
    let temp = private_temp();
    let root = temp.path();
    let (store, _) = populated(root);
    set_duress(&store);
    let guard = std::fs::read(guard_path(&store)).unwrap();
    unlock(root, Mode::Source, phrase(REAL)).unwrap().lock();
    // Abrir con la frase real no altera el registro de guarda.
    assert_eq!(std::fs::read(guard_path(&store)).unwrap(), guard);
    assert!(vault::phrase_opens(&guard_path(&store), DURESS));
}
