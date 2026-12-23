//! El registro de guarda: tamaño fijo, qué frase lo abre y qué se exige para fijarla.
use super::*;

/// Intento de fijar la frase de coacción de `store`: frase actual, frase
/// nueva y su repetición.
fn attempt_on(store: &Path) -> impl Fn(&str, &str, &str) -> Result<(), DuressError> + '_ {
    |current, phrase, confirmation| {
        configure(
            store,
            &secret(current),
            &secret(phrase),
            &secret(confirmation),
        )
    }
}

#[test]
fn guard_record_unset_has_two_cipher_pages_and_no_phrase_opens_it() {
    let _serial = TEST_LOCK.lock();
    let temp = private_temp();
    let (store, _) = populated(temp.path());
    let guard = guard_path(&store);
    let unset = std::fs::read(&guard).unwrap();
    // Dos páginas de SQLCipher: cabecera con el esquema y la tabla.
    assert_eq!(unset.len(), 8192);
    assert!(!unset.starts_with(b"SQLite format 3"));
    assert!(!vault::phrase_opens(&guard, DURESS));
    assert!(!vault::phrase_opens(&guard, REAL));
}

#[test]
fn guard_record_set_keeps_its_size_and_shows_no_phrase() {
    let _serial = TEST_LOCK.lock();
    let temp = private_temp();
    let (store, _) = populated(temp.path());
    let guard = guard_path(&store);
    let unset = std::fs::read(&guard).unwrap();
    assert_eq!(
        configure(&store, &secret(REAL), &secret(DURESS), &secret(DURESS)),
        Ok(())
    );
    let set = std::fs::read(&guard).unwrap();
    assert_eq!(set.len(), unset.len());
    assert_ne!(set, unset);
    assert!(!set.starts_with(b"SQLite format 3"));
    for marker in [DURESS.as_bytes(), REAL.as_bytes(), b"guard"] {
        assert!(!set.windows(marker.len()).any(|w| w == marker));
    }
}

#[test]
fn guard_record_set_opens_only_with_the_duress_phrase() {
    let _serial = TEST_LOCK.lock();
    let temp = private_temp();
    let (store, _) = populated(temp.path());
    let guard = guard_path(&store);
    set_duress(&store);
    assert!(vault::phrase_opens(&guard, DURESS));
    assert!(!vault::phrase_opens(&guard, REAL));
    assert!(!vault::phrase_opens(&guard, WRONG));
}

#[test]
fn duress_phrase_set_does_not_open_the_real_store() {
    let _serial = TEST_LOCK.lock();
    let temp = private_temp();
    let (store, _) = populated(temp.path());
    set_duress(&store);
    // La frase de coacción no abre el almacén real ni lo debilita.
    assert!(!vault::phrase_opens(&store, DURESS));
}

#[test]
fn duress_phrase_set_leaves_no_file_beside_store_lock_and_guard() {
    let _serial = TEST_LOCK.lock();
    let temp = private_temp();
    let (store, _) = populated(temp.path());
    set_duress(&store);
    // Ningún resto: solo almacén, bloqueo y registro.
    assert_eq!(
        names(temp.path()),
        ["source.db", "source.db.guard", "source.db.lock"]
    );
}

#[test]
fn guard_record_cleared_keeps_its_size_and_the_duress_phrase_no_longer_opens_it() {
    let _serial = TEST_LOCK.lock();
    let temp = private_temp();
    let (store, _) = populated(temp.path());
    let guard = guard_path(&store);
    let unset = std::fs::read(&guard).unwrap();
    set_duress(&store);
    assert_eq!(clear(&store), Ok(()));
    let cleared = std::fs::read(&guard).unwrap();
    assert_eq!(cleared.len(), unset.len());
    assert!(!vault::phrase_opens(&guard, DURESS));
}

#[test]
fn configure_with_a_wrong_current_phrase_is_refused_and_keeps_the_guard() {
    let _serial = TEST_LOCK.lock();
    let temp = private_temp();
    let (store, _) = populated(temp.path());
    let before = std::fs::read(guard_path(&store)).unwrap();
    let attempt = attempt_on(&store);
    assert_eq!(attempt(WRONG, DURESS, DURESS), Err(DuressError::Current));
    assert_eq!(std::fs::read(guard_path(&store)).unwrap(), before);
}

#[test]
fn configure_with_a_repetition_that_differs_is_refused_and_keeps_the_guard() {
    let _serial = TEST_LOCK.lock();
    let temp = private_temp();
    let (store, _) = populated(temp.path());
    let before = std::fs::read(guard_path(&store)).unwrap();
    let attempt = attempt_on(&store);
    assert_eq!(attempt(REAL, DURESS, WRONG), Err(DuressError::Phrase));
    assert_eq!(std::fs::read(guard_path(&store)).unwrap(), before);
}

#[test]
fn configure_with_a_phrase_below_the_policy_is_refused_and_keeps_the_guard() {
    let _serial = TEST_LOCK.lock();
    let temp = private_temp();
    let (store, _) = populated(temp.path());
    let before = std::fs::read(guard_path(&store)).unwrap();
    let attempt = attempt_on(&store);
    assert_eq!(attempt(REAL, "corta", "corta"), Err(DuressError::Phrase));
    assert_eq!(std::fs::read(guard_path(&store)).unwrap(), before);
}

#[test]
fn configure_with_the_real_phrase_as_duress_phrase_is_refused_and_keeps_the_guard() {
    let _serial = TEST_LOCK.lock();
    let temp = private_temp();
    let (store, _) = populated(temp.path());
    let before = std::fs::read(guard_path(&store)).unwrap();
    let attempt = attempt_on(&store);
    assert_eq!(attempt(REAL, REAL, REAL), Err(DuressError::Same));
    assert_eq!(std::fs::read(guard_path(&store)).unwrap(), before);
}

#[test]
fn legacy_store_without_guard_gets_one_on_unlock() {
    let _serial = TEST_LOCK.lock();
    let temp = private_temp();
    let (store, _) = populated(temp.path());
    std::fs::remove_file(guard_path(&store)).unwrap();
    unlock(temp.path(), Mode::Source, phrase(REAL))
        .unwrap()
        .lock();
    assert!(guard_path(&store).is_file());
}
