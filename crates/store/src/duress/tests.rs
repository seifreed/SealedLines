use super::*;
use crate::{VaultGate, test_support::TEST_LOCK, vault::Vault};
use sealedlines_app::DuressError;
use sealedlines_app::ports::{CaseStore as _, OpenStore};
use sealedlines_protocol::Decision;
use sealedlines_protocol::{FrozenLine, SourceCase, test_support::SystemTimed as _};
use std::time::Instant;

/// Aprobar una vista que no deja todo el tramo a la vista.
const APPROVE: Decision = Decision::Approve { confirm_all: false };
/// Aprobar confirmando que todo el tramo quedará visible.
const APPROVE_ALL: Decision = Decision::Approve { confirm_all: true };
const REAL: &str = "frase real sintética de las pruebas";
const DURESS: &str = "frase de coacción sintética de pruebas";
const WRONG: &str = "otra frase sintética que no abre nada";

/// La puerta real de la carpeta de `store` y el modo de ese almacén.
fn gate_of(store: &Path) -> (VaultGate, Mode) {
    let gate = VaultGate::new(store.parent().unwrap().to_path_buf());
    let mode = Mode::ALL
        .into_iter()
        .find(|mode| store.file_name().unwrap() == store_name(*mode))
        .unwrap();
    (gate, mode)
}
/// El caso de uso de la frase de coacción sobre la puerta real del almacén
/// `store`.
fn configure(
    store: &Path,
    current: &Zeroizing<String>,
    phrase: &Zeroizing<String>,
    confirmation: &Zeroizing<String>,
) -> Result<(), DuressError> {
    let (gate, mode) = gate_of(store);
    sealedlines_app::session::configure_duress(
        &gate,
        mode,
        current.clone(),
        phrase.clone(),
        confirmation,
    )
}
/// El caso de uso que retira la frase de coacción, sobre la puerta real.
fn clear(store: &Path) -> Result<(), DuressError> {
    let (gate, mode) = gate_of(store);
    sealedlines_app::session::clear_duress(&gate, mode)
}
/// El caso de uso de desbloqueo, con su regla de coacción, sobre la puerta
/// real de la carpeta `root`.
fn unlock(root: &Path, mode: Mode, phrase: Phrase) -> Result<OpenStore, VaultError> {
    sealedlines_app::session::unlock(&VaultGate::new(root.to_path_buf()), mode, phrase)
}
/// Cierra el almacén que entregó el caso de uso y suelta su bloqueo.
trait Close {
    fn lock(self);
}
impl Close for OpenStore {
    fn lock(self) {
        drop(self);
    }
}
/// Recibos de la primera página del almacén.
fn ids(store: &dyn sealedlines_app::ports::CaseStore) -> Vec<String> {
    let listed = store.list_cases(0).unwrap();
    listed.into_iter().map(|entry| entry.id).collect()
}
/// Una frase que cumple la política, como las que entrega el caso de uso.
fn phrase(text: &str) -> Phrase {
    Phrase::new(secret(text)).unwrap()
}
fn secret(text: &str) -> Zeroizing<String> {
    Zeroizing::new(text.into())
}
fn private_temp() -> tempfile::TempDir {
    let directory = tempfile::tempdir().unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(directory.path(), std::fs::Permissions::from_mode(0o700)).unwrap();
    }
    directory
}
fn names(root: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(root)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}
/// Almacén de fuente con un expediente guardado y su registro de guarda.
fn populated(root: &Path) -> (PathBuf, String) {
    let store = root.join(store_name(Mode::Source));
    let mut vault = Vault::create(&store, Mode::Source, phrase(REAL)).unwrap();
    ensure_guard(&store);
    let mut case = SourceCase::new(
        (1..=3)
            .map(|n| FrozenLine {
                alias: "A".into(),
                text: format!("MARCADOR_PRIVADO_BORRADO {n}"),
            })
            .collect(),
        "Destino ficticio".into(),
    )
    .unwrap();
    case.decide_now(case.preview_initial_now(&[3]).unwrap(), APPROVE)
        .unwrap();
    vault.save_source(&case, None).unwrap();
    let id = case.receipt_id().to_owned();
    vault.lock();
    (store, id)
}

#[test]
fn panic_wipe_removes_store_and_companions_and_old_phrase_no_longer_opens() {
    let _serial = TEST_LOCK.lock();
    let temp = private_temp();
    let (store, _) = populated(temp.path());
    let viewer = temp.path().join(store_name(Mode::Viewer));
    Vault::create(&viewer, Mode::Viewer, phrase(REAL))
        .unwrap()
        .lock();
    ensure_guard(&viewer);
    // Restos que SQLite puede dejar tras un corte y un temporal de la guarda.
    for suffix in ["-journal", "-wal", "-shm", ".guard.resto"] {
        let mut name = store.clone().into_os_string();
        name.push(suffix);
        std::fs::write(name, b"RESTO_SINTETICO").unwrap();
    }
    let viewer_before = std::fs::read(&viewer).unwrap();
    assert_eq!(names(temp.path()).len(), 10);

    assert_eq!(destroy_store(&store), Ok(()));
    assert_eq!(
        names(temp.path()),
        ["viewer.db", "viewer.db.guard", "viewer.db.lock"]
    );
    assert_eq!(std::fs::read(&viewer).unwrap(), viewer_before);
    assert_eq!(
        Vault::unlock(&store, Mode::Source, phrase(REAL)).err(),
        Some(VaultError::Open)
    );
    // Repetirlo no falla y el otro modo sigue abriéndose.
    assert_eq!(destroy_store(&store), Ok(()));
    Vault::unlock(&viewer, Mode::Viewer, phrase(REAL))
        .unwrap()
        .lock();
    // Como recién instalado: se puede crear de nuevo con cualquier frase.
    let vault = Vault::create(&store, Mode::Source, phrase(WRONG)).unwrap();
    assert!(vault.list_cases(0).unwrap().is_empty());
    // Sin carpeta de datos tampoco hay nada que hacer.
    assert_eq!(
        destroy_store(&temp.path().join("ausente").join("source.db")),
        Ok(())
    );
}

#[test]
fn guard_record_has_fixed_size_and_only_the_duress_phrase_opens_it() {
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
    assert!(vault::phrase_opens(&guard, DURESS));
    assert!(!vault::phrase_opens(&guard, REAL));
    assert!(!vault::phrase_opens(&guard, WRONG));
    // La frase de coacción no abre el almacén real ni lo debilita.
    assert!(!vault::phrase_opens(&store, DURESS));
    // Ningún resto: solo almacén, bloqueo y registro.
    assert_eq!(
        names(temp.path()),
        ["source.db", "source.db.guard", "source.db.lock"]
    );

    assert_eq!(clear(&store), Ok(()));
    let cleared = std::fs::read(&guard).unwrap();
    assert_eq!(cleared.len(), unset.len());
    assert!(!vault::phrase_opens(&guard, DURESS));
}

#[test]
fn configure_demands_real_phrase_policy_and_a_different_phrase() {
    let _serial = TEST_LOCK.lock();
    let temp = private_temp();
    let (store, _) = populated(temp.path());
    let before = std::fs::read(guard_path(&store)).unwrap();
    let attempt = |current: &str, phrase: &str, confirmation: &str| {
        configure(
            &store,
            &secret(current),
            &secret(phrase),
            &secret(confirmation),
        )
    };
    assert_eq!(attempt(WRONG, DURESS, DURESS), Err(DuressError::Current));
    assert_eq!(attempt(REAL, DURESS, WRONG), Err(DuressError::Phrase));
    assert_eq!(attempt(REAL, "corta", "corta"), Err(DuressError::Phrase));
    assert_eq!(attempt(REAL, REAL, REAL), Err(DuressError::Same));
    assert_eq!(std::fs::read(guard_path(&store)).unwrap(), before);
}

#[test]
fn duress_phrase_destroys_both_modes_and_opens_an_empty_store() {
    let _serial = TEST_LOCK.lock();
    let temp = private_temp();
    let root = temp.path();
    let (store, id) = populated(root);
    let viewer = root.join(store_name(Mode::Viewer));
    Vault::create(&viewer, Mode::Viewer, phrase(REAL))
        .unwrap()
        .lock();
    ensure_guard(&viewer);
    configure(&store, &secret(REAL), &secret(DURESS), &secret(DURESS)).unwrap();

    let vault = unlock(root, Mode::Source, phrase(DURESS)).unwrap();
    assert_eq!(vault.mode(), Mode::Source);
    assert!(vault.list_cases(0).unwrap().is_empty());
    assert!(vault.load_source(&id).is_err());
    vault.lock();
    // El otro modo queda como si nunca se hubiera creado.
    assert_eq!(
        names(root),
        ["source.db", "source.db.guard", "source.db.lock"]
    );
    let bytes = std::fs::read(&store).unwrap();
    assert!(
        !bytes
            .windows(b"MARCADOR_PRIVADO_BORRADO".len())
            .any(|w| w == b"MARCADOR_PRIVADO_BORRADO")
    );
    // La frase real ya no abre nada; la de coacción es ahora la frase
    // corriente del almacén nuevo y no vuelve a destruir.
    assert_eq!(
        unlock(root, Mode::Source, phrase(REAL)).err(),
        Some(VaultError::Open)
    );
    assert!(!vault::phrase_opens(&guard_path(&store), DURESS));
    let mut vault = unlock(root, Mode::Source, phrase(DURESS)).unwrap();
    let mut case = SourceCase::new(
        vec![FrozenLine {
            alias: "A".into(),
            text: "Mensaje ficticio posterior".into(),
        }],
        "Destino ficticio".into(),
    )
    .unwrap();
    case.decide_now(case.preview_initial_now(&[1]).unwrap(), APPROVE_ALL)
        .unwrap();
    vault.save_source(&case, None).unwrap();
    vault.lock();
    let vault = unlock(root, Mode::Source, phrase(DURESS)).unwrap();
    assert_eq!(vault.list_cases(0).unwrap().len(), 1);
}

#[test]
fn real_phrase_keeps_working_and_wrong_phrase_behaves_as_before() {
    let _serial = TEST_LOCK.lock();
    let temp = private_temp();
    let root = temp.path();
    let (store, id) = populated(root);
    configure(&store, &secret(REAL), &secret(DURESS), &secret(DURESS)).unwrap();
    let before = std::fs::read(&store).unwrap();
    let guard = std::fs::read(guard_path(&store)).unwrap();

    assert_eq!(
        unlock(root, Mode::Source, phrase(WRONG)).err(),
        Some(VaultError::Open)
    );
    assert_eq!(
        unlock(root, Mode::Viewer, phrase(REAL)).err(),
        Some(VaultError::Open)
    );
    assert_eq!(std::fs::read(&store).unwrap(), before);
    assert_eq!(std::fs::read(guard_path(&store)).unwrap(), guard);

    for _ in 0..2 {
        let vault = unlock(root, Mode::Source, phrase(REAL)).unwrap();
        assert_eq!(ids(&*vault), std::slice::from_ref(&id));
        assert!(vault.load_source(&id).is_ok());
        vault.lock();
    }
    // Abrir con la frase real no altera el registro de guarda.
    assert_eq!(std::fs::read(guard_path(&store)).unwrap(), guard);
    assert!(vault::phrase_opens(&guard_path(&store), DURESS));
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

#[test]
fn wipe_refuses_a_store_open_in_another_session_and_touches_nothing() {
    let _serial = TEST_LOCK.lock();
    let temp = private_temp();
    let (store, id) = populated(temp.path());
    let before = std::fs::read(&store).unwrap();
    let open = Vault::unlock(&store, Mode::Source, phrase(REAL)).unwrap();
    assert_eq!(destroy_store(&store), Err(VaultError::Locked));
    assert_eq!(std::fs::read(&store).unwrap(), before);
    assert!(open.load_source(&id).is_ok());
    open.lock();
    assert_eq!(destroy_store(&store), Ok(()));
    assert!(names(temp.path()).is_empty());
}

#[cfg(unix)]
#[test]
fn io_failure_midway_is_reported_and_never_looks_like_a_clean_wipe() {
    use std::os::unix::fs::PermissionsExt;
    let _serial = TEST_LOCK.lock();
    // SAFETY: `geteuid` no recibe argumentos, no falla y no toca memoria.
    if unsafe { libc::geteuid() } == 0 {
        eprintln!("Como superusuario los permisos no impiden la escritura: prueba omitida");
        return;
    }
    let chmod = |path: &Path, mode: u32| {
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap();
    };

    // 1. No se puede sobrescribir ni eliminar: el almacén sigue intacto y se dice.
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

    // 2. Se sobrescribe pero no se puede eliminar: contenido destruido, restos avisados.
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
    // Al repetirlo con la carpeta accesible no queda nada.
    assert_eq!(destroy_store(&store), Ok(()));
    assert!(names(temp.path()).is_empty());
}

#[test]
fn wipe_events_carry_step_and_kind_and_duress_paths_are_silent() {
    use sealedlines_diagnostics::testing::capture;
    let _serial = TEST_LOCK.lock();
    let temp = private_temp();
    let (store, _) = populated(temp.path());
    let ((), events) = capture(|| {
        ensure_guard(&store);
        configure(&store, &secret(REAL), &secret(DURESS), &secret(DURESS)).unwrap();
        assert!(configure(&store, &secret(WRONG), &secret(DURESS), &secret(DURESS)).is_err());
        clear(&store).unwrap();
    });
    assert!(events.is_empty(), "{events:?}");

    let open = Vault::unlock(&store, Mode::Source, phrase(REAL)).unwrap();
    let (result, events) = capture(|| destroy_store(&store));
    assert_eq!(result, Err(VaultError::Locked));
    assert_eq!(events.len(), 1);
    assert_eq!(events[0]["event_name"], "vault.lock_contention");
    open.lock();

    #[cfg(unix)]
    // SAFETY: `geteuid` no recibe argumentos, no falla y no toca memoria.
    if unsafe { libc::geteuid() } != 0 {
        use std::os::unix::fs::PermissionsExt;
        let chmod = |mode: u32| {
            std::fs::set_permissions(temp.path(), std::fs::Permissions::from_mode(mode)).unwrap();
        };
        chmod(0o500);
        let (result, events) = capture(|| destroy_store(&store));
        chmod(0o700);
        assert_eq!(result, Err(VaultError::WipeResidue));
        let failed = sealedlines_diagnostics::testing::named(&events, "vault.wipe_failed");
        assert_eq!(failed.len(), 3);
        for event in failed {
            assert_eq!(event["level"], "WARN");
            assert_eq!(event["step"], "remove");
            assert_eq!(event["error_type"], "PermissionDenied");
            assert_eq!(event["error_code"], "VAULT_WIPE");
        }
        let all = serde_json::to_string(&events).unwrap();
        assert!(!all.contains("[redacted]") && !all.contains("source.db"));
    }
    let (result, events) = capture(|| destroy_store(&store));
    assert_eq!(result, Ok(()));
    assert!(events.is_empty(), "{events:?}");
}

/// Medición, no comprobación: tiempos de los tres desenlaces de un desbloqueo.
/// `cargo test --release -p sealedlines-store --lib measure_unlock -- --ignored --nocapture`
#[test]
#[ignore = "medición manual del canal de tiempo"]
fn measure_unlock_timings_for_real_wrong_and_duress_phrases() {
    let _serial = TEST_LOCK.lock();
    let median = |mut samples: Vec<u128>| {
        samples.sort();
        samples[samples.len() / 2]
    };
    let (mut real, mut wrong, mut duress) = (Vec::new(), Vec::new(), Vec::new());
    for _ in 0..7 {
        let temp = private_temp();
        let root = temp.path();
        let (store, _) = populated(root);
        configure(&store, &secret(REAL), &secret(DURESS), &secret(DURESS)).unwrap();
        let start = Instant::now();
        unlock(root, Mode::Source, phrase(REAL)).unwrap().lock();
        real.push(start.elapsed().as_millis());
        let start = Instant::now();
        assert!(unlock(root, Mode::Source, phrase(WRONG)).is_err());
        wrong.push(start.elapsed().as_millis());
        let start = Instant::now();
        unlock(root, Mode::Source, phrase(DURESS)).unwrap().lock();
        duress.push(start.elapsed().as_millis());
    }
    eprintln!(
        "mediana en ms: frase real {}, incorrecta {}, coacción {}",
        median(real),
        median(wrong),
        median(duress)
    );
}
