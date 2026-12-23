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
mod tests;
