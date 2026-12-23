//! Borrado de pánico y frase de coacción.
//!
//! Junto a cada almacén hay siempre un «registro de guarda»: una base SQLCipher
//! mínima, de tamaño fijo. Sin frase de coacción está cifrada con una clave
//! aleatoria que se descarta; con ella, con la frase de coacción. Comprobar una
//! frase es intentar abrir ese registro, así que el coste es el del propio
//! SQLCipher y no hay primitivas propias. Ver `docs/decisions/0014`.
//!
//! Nada de este módulo deja constancia en el registro de diagnóstico salvo el
//! borrado de pánico voluntario: el uso o la configuración de la frase de
//! coacción no deben poder distinguirse de un desbloqueo corriente.
use crate::vault::{self, Mode, Vault, VaultError};
use rusqlite::{Connection, OpenFlags};
use std::{
    fs::OpenOptions,
    io::Write,
    path::{Path, PathBuf},
    time::{Instant, SystemTime},
};
use zeroize::Zeroizing;

pub(crate) const MODES: [Mode; 2] = [Mode::Source, Mode::Viewer];

pub(crate) fn store_name(mode: Mode) -> &'static str {
    match mode {
        Mode::Source => "source.db",
        Mode::Viewer => "viewer.db",
    }
}

fn guard_path(store: &Path) -> PathBuf {
    store.with_added_extension("guard")
}

/// Clave en bruto de 256 bits para el registro sin frase: SQLCipher la usa sin
/// derivación, así que crearlo no cuesta lo que una frase.
fn random_key() -> Zeroizing<String> {
    Zeroizing::new(format!(
        "x'{}{}'",
        uuid::Uuid::new_v4().simple(),
        uuid::Uuid::new_v4().simple()
    ))
}

/// Escribe el registro de guarda cifrado con `key` y sustituye el anterior de
/// forma atómica. El contenido es idéntico en todos los casos; solo cambia la clave.
fn write_guard(store: &Path, key: &str) -> Result<(), ()> {
    let parent = store.parent().ok_or(())?;
    let name = guard_path(store);
    let prefix = format!("{}.", name.file_name().and_then(|n| n.to_str()).ok_or(())?);
    // El prefijo deja cualquier resto al alcance del borrado de pánico.
    let temporary = tempfile::Builder::new()
        .prefix(&prefix)
        .tempfile_in(parent)
        .map_err(drop)?;
    {
        let connection = Connection::open_with_flags(
            temporary.path(),
            OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )
        .map_err(drop)?;
        if !vault::apply_key(&connection, key) {
            return Err(());
        }
        connection
            .execute_batch(
                "PRAGMA journal_mode=OFF; PRAGMA synchronous=FULL; PRAGMA cipher_memory_security=ON; \
                 CREATE TABLE guard (id INTEGER PRIMARY KEY CHECK(id=1)); INSERT INTO guard VALUES (1);",
            )
            .map_err(drop)?;
        connection.close().map_err(drop)?;
    }
    temporary.as_file().sync_all().map_err(drop)?;
    temporary.persist(&name).map_err(drop)?;
    #[cfg(unix)]
    std::fs::File::open(parent)
        .and_then(|directory| directory.sync_all())
        .map_err(drop)?;
    Ok(())
}

/// Garantiza que el registro existe y renueva su fecha de modificación, para
/// que esa fecha no señale cuándo se configuró algo. Es un esfuerzo razonable:
/// si falla, el almacén funciona igual.
pub(crate) fn ensure_guard(store: &Path) {
    let name = guard_path(store);
    if !std::fs::symlink_metadata(&name).is_ok_and(|m| m.file_type().is_file()) {
        let _ = std::fs::remove_file(&name);
        let _ = write_guard(store, &random_key());
        return;
    }
    if let Ok(file) = OpenOptions::new().write(true).open(&name) {
        let _ = file.set_modified(SystemTime::now());
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DuressError {
    Current,
    Phrase,
    Same,
    Write,
}
impl std::fmt::Display for DuressError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Current => "La frase actual del almacén no es correcta",
            Self::Phrase => "Revisa la frase y su confirmación (15 caracteres a 512 bytes)",
            Self::Same => "La frase de coacción debe ser distinta de la frase del almacén",
            Self::Write => "No se pudo guardar el cambio. No se ha modificado nada",
        })
    }
}

/// Guarda la frase de coacción del almacén abierto. Exige la frase real para
/// garantizar que ambas son distintas: nunca se conserva tras abrir.
pub(crate) fn configure(
    store: &Path,
    current: &Zeroizing<String>,
    phrase: &Zeroizing<String>,
    confirmation: &Zeroizing<String>,
) -> Result<(), DuressError> {
    if vault::validate_phrase(phrase).is_err() || phrase.as_str() != confirmation.as_str() {
        return Err(DuressError::Phrase);
    }
    if phrase.as_str() == current.as_str() {
        return Err(DuressError::Same);
    }
    if vault::validate_phrase(current).is_err() || !vault::phrase_opens(store, current) {
        return Err(DuressError::Current);
    }
    write_guard(store, phrase).map_err(|()| DuressError::Write)
}

/// Quita la frase de coacción: el registro vuelve a cifrarse con una clave que
/// nadie conoce. Un almacén recién creado empieza así, sin heredar nada.
pub(crate) fn clear(store: &Path) -> Result<(), DuressError> {
    write_guard(store, &random_key()).map_err(|()| DuressError::Write)
}

fn wipe_failed(step: &'static str, kind: Option<std::io::ErrorKind>) {
    tracing::warn!(
        event_name = "vault.wipe_failed",
        step,
        error_code = VaultError::Wipe.code(),
        error_type = kind.map(tracing::field::debug),
        "Un paso del borrado del almacén no se completó"
    );
}

fn overwrite(path: &Path) -> std::io::Result<()> {
    let mut options = OpenOptions::new();
    options.write(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(libc::O_NOFOLLOW);
    }
    let mut file = options.open(path)?;
    let mut remaining = file.metadata()?.len();
    let zeros = [0u8; 64 * 1024];
    // Desde el principio: la sal de SQLCipher está en los primeros 16 bytes.
    while remaining > 0 {
        let chunk = remaining.min(zeros.len() as u64) as usize;
        file.write_all(&zeros[..chunk])?;
        remaining -= chunk as u64;
    }
    file.sync_all()
}

/// Destruye un almacén y todo lo que lo acompaña (diario, WAL, memoria
/// compartida, bloqueo, registro de guarda y temporales): sobrescribe cada
/// archivo, lo sincroniza y lo elimina. Primero el almacén, cuya cabecera
/// contiene la sal sin la que nada se descifra.
///
/// `Ok` significa que no queda ningún archivo. `WipeResidue`, que todo lo que
/// queda se sobrescribió. `Wipe`, que puede quedar material sin destruir.
/// Si otra sesión tiene abierto el almacén no se toca nada (`Locked`).
pub(crate) fn destroy_store(store: &Path) -> Result<(), VaultError> {
    let (Some(parent), Some(name)) = (store.parent(), store.file_name().and_then(|n| n.to_str()))
    else {
        wipe_failed("path", None);
        return Err(VaultError::Wipe);
    };
    let siblings = || -> std::io::Result<Vec<PathBuf>> {
        let mut found = Vec::new();
        for entry in std::fs::read_dir(parent)? {
            let entry = entry?;
            if entry
                .file_name()
                .to_str()
                .is_some_and(|n| n.starts_with(name))
                && !entry.file_type()?.is_dir()
            {
                found.push(entry.path());
            }
        }
        Ok(found)
    };
    let listed = match siblings() {
        Ok(files) => files,
        // Sin carpeta de datos no hay nada que borrar.
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(error) => {
            wipe_failed("enumerate", Some(error.kind()));
            return Err(VaultError::Wipe);
        }
    };
    if listed.is_empty() {
        return Ok(());
    }
    let lock = vault::lock_file(store)?;
    // El bloqueo recién tomado puede haber creado su archivo.
    let mut files = siblings().unwrap_or(listed);
    files.sort_by_key(|path| path != store);
    let (mut live, mut residue) = (false, false);
    for file in &files {
        let regular = std::fs::symlink_metadata(file).is_ok_and(|m| m.file_type().is_file());
        // Un enlace se retira sin seguirlo: su destino no es del almacén.
        let overwritten = !regular
            || overwrite(file)
                .map_err(|error| wipe_failed("overwrite", Some(error.kind())))
                .is_ok();
        match std::fs::remove_file(file) {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => {
                wipe_failed("remove", Some(error.kind()));
                residue = true;
                live |= !overwritten;
            }
        }
    }
    drop(lock);
    #[cfg(unix)]
    if let Err(error) = std::fs::File::open(parent).and_then(|directory| directory.sync_all()) {
        wipe_failed("dir_sync", Some(error.kind()));
    }
    if live {
        Err(VaultError::Wipe)
    } else if residue {
        Err(VaultError::WipeResidue)
    } else {
        Ok(())
    }
}

/// Ejecuta `run` sin que ningún evento llegue al registro de diagnóstico.
fn silent<T>(run: impl FnOnce() -> T) -> T {
    // Un único registro mudo y permanente: mientras exista, `tracing` no decide
    // el interés de un punto de emisión nuevo por el hilo que lo estrena, y lo
    // que se estrene aquí dentro sigue registrándose fuera con normalidad.
    static QUIET: std::sync::OnceLock<tracing::Dispatch> = std::sync::OnceLock::new();
    let quiet =
        QUIET.get_or_init(|| tracing::Dispatch::new(tracing::subscriber::NoSubscriber::default()));
    tracing::dispatcher::with_default(quiet, run)
}

/// Desbloqueo de un almacén existente. Si la frase es la de coacción, destruye
/// los almacenes de ambos modos y entrega uno nuevo y vacío creado con esa
/// frase, con la misma constancia que un desbloqueo corriente.
pub(crate) fn unlock(
    root: &Path,
    mode: Mode,
    phrase: Zeroizing<String>,
) -> Result<Vault, VaultError> {
    let store = root.join(store_name(mode));
    // La comprobación se hace siempre y cuesta siempre lo mismo.
    if vault::validate_phrase(&phrase).is_ok() && vault::phrase_opens(&guard_path(&store), &phrase)
    {
        return coerced(root, mode, phrase);
    }
    let vault = Vault::unlock(&store, mode, phrase)?;
    ensure_guard(&store);
    Ok(vault)
}

fn coerced(root: &Path, mode: Mode, phrase: Zeroizing<String>) -> Result<Vault, VaultError> {
    let start = Instant::now();
    let store = root.join(store_name(mode));
    let created = silent(|| {
        let mut outcome = Ok(());
        // El almacén del modo actual primero; se intentan los dos aunque uno falle.
        for target in [mode].into_iter().chain(MODES) {
            if let Err(error) = destroy_store(&root.join(store_name(target))) {
                outcome = Err(error);
            }
        }
        outcome?;
        let vault = Vault::create(&store, mode, phrase.clone(), phrase)?;
        write_guard(&store, &random_key()).map_err(|()| VaultError::Open)?;
        Ok::<_, VaultError>(vault)
    });
    match created {
        Ok(vault) => {
            vault.announce_current(start);
            Ok(vault)
        }
        // Un fallo aquí se presenta como cualquier frase que no abre.
        Err(_) => Err(vault::key_rejected(mode, "NotADatabase")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{FrozenLine, SourceCase, vault::TEST_LOCK};

    const REAL: &str = "frase real sintética de las pruebas";
    const DURESS: &str = "frase de coacción sintética de pruebas";
    const WRONG: &str = "otra frase sintética que no abre nada";

    fn secret(text: &str) -> Zeroizing<String> {
        Zeroizing::new(text.into())
    }
    fn private_temp() -> tempfile::TempDir {
        let directory = tempfile::tempdir().unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(directory.path(), std::fs::Permissions::from_mode(0o700))
                .unwrap();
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
        let mut vault = Vault::create(&store, Mode::Source, secret(REAL), secret(REAL)).unwrap();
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
        case.decide(case.preview_initial(&[3]).unwrap(), true, false)
            .unwrap();
        vault.save_source(&case).unwrap();
        let id = case.receipt_id().to_owned();
        vault.lock();
        (store, id)
    }

    #[test]
    fn panic_wipe_removes_store_and_companions_and_old_phrase_no_longer_opens() {
        let _serial = TEST_LOCK.lock().unwrap();
        let temp = private_temp();
        let (store, _) = populated(temp.path());
        let viewer = temp.path().join(store_name(Mode::Viewer));
        Vault::create(&viewer, Mode::Viewer, secret(REAL), secret(REAL))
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
            Vault::unlock(&store, Mode::Source, secret(REAL)).err(),
            Some(VaultError::Open)
        );
        // Repetirlo no falla y el otro modo sigue abriéndose.
        assert_eq!(destroy_store(&store), Ok(()));
        Vault::unlock(&viewer, Mode::Viewer, secret(REAL))
            .unwrap()
            .lock();
        // Como recién instalado: se puede crear de nuevo con cualquier frase.
        let vault = Vault::create(&store, Mode::Source, secret(WRONG), secret(WRONG)).unwrap();
        assert!(vault.list_cases(0).unwrap().is_empty());
        // Sin carpeta de datos tampoco hay nada que hacer.
        assert_eq!(
            destroy_store(&temp.path().join("ausente").join("source.db")),
            Ok(())
        );
    }

    #[test]
    fn guard_record_has_fixed_size_and_only_the_duress_phrase_opens_it() {
        let _serial = TEST_LOCK.lock().unwrap();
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
        let _serial = TEST_LOCK.lock().unwrap();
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
        let _serial = TEST_LOCK.lock().unwrap();
        let temp = private_temp();
        let root = temp.path();
        let (store, id) = populated(root);
        let viewer = root.join(store_name(Mode::Viewer));
        Vault::create(&viewer, Mode::Viewer, secret(REAL), secret(REAL))
            .unwrap()
            .lock();
        ensure_guard(&viewer);
        configure(&store, &secret(REAL), &secret(DURESS), &secret(DURESS)).unwrap();

        let vault = unlock(root, Mode::Source, secret(DURESS)).unwrap();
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
            unlock(root, Mode::Source, secret(REAL)).err(),
            Some(VaultError::Open)
        );
        assert!(!vault::phrase_opens(&guard_path(&store), DURESS));
        let mut vault = unlock(root, Mode::Source, secret(DURESS)).unwrap();
        let mut case = SourceCase::new(
            vec![FrozenLine {
                alias: "A".into(),
                text: "Mensaje ficticio posterior".into(),
            }],
            "Destino ficticio".into(),
        )
        .unwrap();
        case.decide(case.preview_initial(&[1]).unwrap(), true, true)
            .unwrap();
        vault.save_source(&case).unwrap();
        vault.lock();
        let vault = unlock(root, Mode::Source, secret(DURESS)).unwrap();
        assert_eq!(vault.list_cases(0).unwrap().len(), 1);
    }

    #[test]
    fn real_phrase_keeps_working_and_wrong_phrase_behaves_as_before() {
        let _serial = TEST_LOCK.lock().unwrap();
        let temp = private_temp();
        let root = temp.path();
        let (store, id) = populated(root);
        configure(&store, &secret(REAL), &secret(DURESS), &secret(DURESS)).unwrap();
        let before = std::fs::read(&store).unwrap();
        let guard = std::fs::read(guard_path(&store)).unwrap();

        assert_eq!(
            unlock(root, Mode::Source, secret(WRONG)).err(),
            Some(VaultError::Open)
        );
        assert_eq!(
            unlock(root, Mode::Source, secret("corta")).err(),
            Some(VaultError::Phrase)
        );
        assert_eq!(
            unlock(root, Mode::Viewer, secret(REAL)).err(),
            Some(VaultError::Open)
        );
        assert_eq!(std::fs::read(&store).unwrap(), before);
        assert_eq!(std::fs::read(guard_path(&store)).unwrap(), guard);

        for _ in 0..2 {
            let vault = unlock(root, Mode::Source, secret(REAL)).unwrap();
            assert_eq!(vault.list_cases(0).unwrap(), std::slice::from_ref(&id));
            assert!(vault.load_source(&id).is_ok());
            vault.lock();
        }
        // Abrir con la frase real no altera el registro de guarda.
        assert_eq!(std::fs::read(guard_path(&store)).unwrap(), guard);
        assert!(vault::phrase_opens(&guard_path(&store), DURESS));
    }

    #[test]
    fn legacy_store_without_guard_gets_one_on_unlock() {
        let _serial = TEST_LOCK.lock().unwrap();
        let temp = private_temp();
        let (store, _) = populated(temp.path());
        std::fs::remove_file(guard_path(&store)).unwrap();
        unlock(temp.path(), Mode::Source, secret(REAL))
            .unwrap()
            .lock();
        assert!(guard_path(&store).is_file());
    }

    #[test]
    fn wipe_refuses_a_store_open_in_another_session_and_touches_nothing() {
        let _serial = TEST_LOCK.lock().unwrap();
        let temp = private_temp();
        let (store, id) = populated(temp.path());
        let before = std::fs::read(&store).unwrap();
        let open = Vault::unlock(&store, Mode::Source, secret(REAL)).unwrap();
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
        let _serial = TEST_LOCK.lock().unwrap();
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
        let vault = Vault::unlock(&store, Mode::Source, secret(REAL)).unwrap();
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
            Vault::unlock(&store, Mode::Source, secret(REAL)).err(),
            Some(VaultError::Open)
        );
        // Al repetirlo con la carpeta accesible no queda nada.
        assert_eq!(destroy_store(&store), Ok(()));
        assert!(names(temp.path()).is_empty());
    }

    #[test]
    fn wipe_events_carry_step_and_kind_and_duress_paths_are_silent() {
        use sealedlines_diagnostics::testing::capture;
        let _serial = TEST_LOCK.lock().unwrap();
        let temp = private_temp();
        let (store, _) = populated(temp.path());
        let ((), events) = capture(|| {
            ensure_guard(&store);
            configure(&store, &secret(REAL), &secret(DURESS), &secret(DURESS)).unwrap();
            assert!(configure(&store, &secret(WRONG), &secret(DURESS), &secret(DURESS)).is_err());
            clear(&store).unwrap();
        });
        assert!(events.is_empty(), "{events:?}");

        let open = Vault::unlock(&store, Mode::Source, secret(REAL)).unwrap();
        let (result, events) = capture(|| destroy_store(&store));
        assert_eq!(result, Err(VaultError::Locked));
        assert_eq!(events.len(), 1);
        assert_eq!(events[0]["event_name"], "vault.lock_contention");
        open.lock();

        #[cfg(unix)]
        if unsafe { libc::geteuid() } != 0 {
            use std::os::unix::fs::PermissionsExt;
            let chmod = |mode: u32| {
                std::fs::set_permissions(temp.path(), std::fs::Permissions::from_mode(mode))
                    .unwrap();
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
    /// `cargo test --release -p sealedlines-protocol --lib measure_unlock -- --ignored --nocapture`
    #[test]
    #[ignore = "medición manual del canal de tiempo"]
    fn measure_unlock_timings_for_real_wrong_and_duress_phrases() {
        let _serial = TEST_LOCK.lock().unwrap();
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
            unlock(root, Mode::Source, secret(REAL)).unwrap().lock();
            real.push(start.elapsed().as_millis());
            let start = Instant::now();
            assert!(unlock(root, Mode::Source, secret(WRONG)).is_err());
            wrong.push(start.elapsed().as_millis());
            let start = Instant::now();
            unlock(root, Mode::Source, secret(DURESS)).unwrap().lock();
            duress.push(start.elapsed().as_millis());
        }
        eprintln!(
            "mediana en ms: frase real {}, incorrecta {}, coacción {}",
            median(real),
            median(wrong),
            median(duress)
        );
    }
}
