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

/// La fecha del registro de guarda no señala cuándo se fijó la frase de
/// coacción: cada desbloqueo la renueva, sin cambiar su contenido.
#[test]
fn guard_record_date_is_renewed_without_changing_its_content() {
    use std::time::{Duration, SystemTime};
    const LONG_AGO: Duration = Duration::from_secs(40 * 24 * 60 * 60);
    let _serial = TEST_LOCK.lock();
    let temp = private_temp();
    let (store, _) = populated(temp.path());
    set_duress(&store);
    let guard = guard_path(&store);
    let content = std::fs::read(&guard).unwrap();
    let configured = SystemTime::now() - LONG_AGO;
    let file = OpenOptions::new().write(true).open(&guard).unwrap();
    file.set_modified(configured).unwrap();
    drop(file);
    let dated = || std::fs::metadata(&guard).unwrap().modified().unwrap();
    assert!(dated() < SystemTime::now() - LONG_AGO / 2);
    let before = SystemTime::now();
    ensure_guard(&store);
    // Los sistemas de archivos redondean la fecha: se deja un margen.
    assert!(dated() + Duration::from_secs(5) >= before, "{:?}", dated());
    assert_eq!(std::fs::read(&guard).unwrap(), content);
    assert!(vault::phrase_opens(&guard, DURESS));
}

/// Lo que ocupa el sitio del registro de guarda sin ser un archivo regular
/// no se sigue ni se conserva: se sustituye por un registro que nada abre.
#[cfg(unix)]
#[test]
fn link_in_place_of_the_guard_record_is_replaced_and_its_target_left_untouched() {
    let _serial = TEST_LOCK.lock();
    let temp = private_temp();
    let (store, _) = populated(temp.path());
    let guard = guard_path(&store);
    let foreign = temp.path().join("ajeno.txt");
    std::fs::write(&foreign, b"contenido ajeno").unwrap();
    std::fs::remove_file(&guard).unwrap();
    std::os::unix::fs::symlink(&foreign, &guard).unwrap();
    ensure_guard(&store);
    assert!(std::fs::symlink_metadata(&guard).unwrap().is_file());
    assert_eq!(std::fs::read(&guard).unwrap().len(), 8192);
    assert_eq!(std::fs::read(&foreign).unwrap(), b"contenido ajeno");
}

/// La clave del registro sin frase tiene la forma que SQLCipher toma sin
/// derivar (`x'` y 64 dígitos hexadecimales), y cada una es distinta.
#[test]
fn key_of_an_unset_guard_is_a_raw_cipher_key_and_never_the_same() {
    let key = random_key().unwrap();
    let digits = key
        .strip_prefix("x'")
        .and_then(|rest| rest.strip_suffix('\''))
        .unwrap();
    assert_eq!(digits.len(), 64);
    assert!(
        digits
            .bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
    );
    assert_ne!(*key, *random_key().unwrap());
    assert_ne!(digits, "0".repeat(64));
}

/// El temporal del registro lleva su nombre por delante y está en su
/// carpeta: lo que quedara de una escritura cortada es del almacén.
#[test]
fn temporary_of_the_guard_record_carries_its_name() {
    let temp = private_temp();
    let name = guard_path(&temp.path().join("source.db"));
    let temporary = temporary_beside(&name).unwrap();
    assert_eq!(temporary.path().parent(), Some(temp.path()));
    let file = temporary.path().file_name().unwrap().to_str().unwrap();
    assert!(file.starts_with("source.db.guard."), "{file}");
    assert!(file.len() > "source.db.guard.".len());
}
