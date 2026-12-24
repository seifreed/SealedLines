//! Borrado de pánico y frase de coacción.
//!
//! Junto a cada almacén hay siempre un «registro de guarda»: una base SQLCipher
//! mínima, de tamaño fijo. Sin frase de coacción está cifrada con una clave
//! aleatoria que se descarta; con ella, con la frase de coacción. Comprobar una
//! frase es intentar abrir ese registro, así que el coste es el del propio
//! SQLCipher y no hay primitivas propias. Ver `docs/decisions/0014`.
//!
//! Este módulo solo ejecuta: escribe y prueba el registro de guarda y, en
//! `wipe`, destruye archivos. Cuándo una frase destruye, qué se destruye y en qué orden lo
//! decide `sealedlines_app::session`.
//!
//! Nada de este módulo deja constancia en el registro de diagnóstico salvo los
//! pasos de un borrado que no se completa: el uso o la configuración de la
//! frase de coacción no deben poder distinguirse de un desbloqueo corriente.
mod wipe;

use super::vault::{self, Mode};
use rusqlite::{Connection, OpenFlags};
use sealedlines_app::{phrase::Phrase, ports::GuardUnsaved};
use std::{
    fmt::Write as _,
    fs::OpenOptions,
    path::{Path, PathBuf},
    time::SystemTime,
};
pub(crate) use wipe::destroy_store;
use zeroize::Zeroizing;

pub(crate) fn store_name(mode: Mode) -> &'static str {
    match mode {
        Mode::Source => "source.db",
        Mode::Viewer => "viewer.db",
    }
}

/// Extensión del registro de guarda que acompaña a cada almacén.
const GUARD_EXTENSION: &str = "guard";

fn guard_path(store: &Path) -> PathBuf {
    store.with_added_extension(GUARD_EXTENSION)
}

/// Bytes de una clave en bruto de SQLCipher.
const RAW_KEY_BYTES: usize = 32;

/// Clave en bruto para el registro sin frase: los 64 dígitos hexadecimales
/// que SQLCipher usa sin derivación, así que crearlo no cuesta lo que una
/// frase. Sale del generador del sistema, nadie la conoce y se descarta al
/// terminar.
fn random_key() -> Result<Zeroizing<String>, GuardError> {
    let mut bytes = Zeroizing::new([0u8; RAW_KEY_BYTES]);
    getrandom::fill(bytes.as_mut_slice()).map_err(|_| GuardError::Entropy)?;
    let mut key = Zeroizing::new(String::with_capacity(RAW_KEY_BYTES * 2 + 3));
    key.push_str("x'");
    for byte in bytes.iter() {
        // Escribir en un `String` no falla; el error solo existe en la firma.
        write!(key, "{byte:02x}").map_err(|_| GuardError::Entropy)?;
    }
    key.push('\'');
    Ok(key)
}

/// Motivo por el que no se escribió el registro de guarda. No se registra:
/// configurar la frase de coacción no deja rastro en el diagnóstico.
enum GuardError {
    /// El almacén no tiene carpeta o su nombre no es texto.
    Path,
    /// El archivo temporal no se pudo crear, sincronizar o renombrar.
    File,
    /// El motor no aceptó la clave o no escribió el registro.
    Engine,
    /// El sistema no dio azar para la clave que nadie conoce.
    Entropy,
}
impl From<std::io::Error> for GuardError {
    fn from(_: std::io::Error) -> Self {
        Self::File
    }
}
impl From<tempfile::PersistError> for GuardError {
    fn from(_: tempfile::PersistError) -> Self {
        Self::File
    }
}
impl From<rusqlite::Error> for GuardError {
    fn from(_: rusqlite::Error) -> Self {
        Self::Engine
    }
}

/// Deja en `file` una base mínima cifrada con `key`. El contenido es idéntico
/// en todos los casos; solo cambia la clave.
fn write_guard_record(file: &Path, key: &str) -> Result<(), GuardError> {
    let connection = Connection::open_with_flags(
        file,
        OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?;
    if !vault::apply_key(&connection, key) {
        return Err(GuardError::Engine);
    }
    connection.execute_batch(
        "PRAGMA journal_mode=OFF; PRAGMA synchronous=FULL; PRAGMA cipher_memory_security=ON; \
         CREATE TABLE guard (id INTEGER PRIMARY KEY CHECK(id=1)); INSERT INTO guard VALUES (1);",
    )?;
    connection.close().map_err(|(_, error)| error)?;
    Ok(())
}

/// Escribe el registro de guarda cifrado con `key` y sustituye el anterior de
/// forma atómica.
fn write_guard(store: &Path, key: &str) -> Result<(), GuardError> {
    let parent = store.parent().ok_or(GuardError::Path)?;
    let name = guard_path(store);
    let prefix = format!(
        "{}.",
        name.file_name()
            .and_then(|n| n.to_str())
            .ok_or(GuardError::Path)?
    );
    // El prefijo deja cualquier resto al alcance del borrado de pánico.
    let temporary = tempfile::Builder::new()
        .prefix(&prefix)
        .tempfile_in(parent)?;
    write_guard_record(temporary.path(), key)?;
    temporary.as_file().sync_all()?;
    temporary.persist(&name)?;
    #[cfg(unix)]
    std::fs::File::open(parent).and_then(|directory| directory.sync_all())?;
    Ok(())
}

/// Escribe el registro de guarda cifrado con una clave que nadie conoce:
/// ninguna frase lo abre.
fn write_unopenable_guard(store: &Path) -> Result<(), GuardError> {
    write_guard(store, &random_key()?)
}

/// Garantiza que el registro existe y renueva su fecha de modificación, para
/// que esa fecha no señale cuándo se configuró algo. Es un esfuerzo razonable:
/// si falla, el almacén funciona igual.
pub(crate) fn ensure_guard(store: &Path) {
    let name = guard_path(store);
    if !std::fs::symlink_metadata(&name).is_ok_and(|m| m.file_type().is_file()) {
        let _ = std::fs::remove_file(&name);
        let _ = write_unopenable_guard(store);
        return;
    }
    if let Ok(file) = OpenOptions::new().write(true).open(&name) {
        let _ = file.set_modified(SystemTime::now());
    }
}

/// La frase abre el registro de guarda del almacén: es su frase de coacción.
/// Cuesta lo mismo que probar una frase en el almacén.
pub(crate) fn guard_opens(store: &Path, phrase: &Phrase) -> bool {
    vault::phrase_opens(&guard_path(store), phrase.as_str())
}

/// Cifra el registro de guarda con `phrase`, que pasa a ser la de coacción.
/// Sin frase, con una clave que nadie conoce: ninguna frase lo abre.
pub(crate) fn set_guard(store: &Path, phrase: Option<&Phrase>) -> Result<(), GuardUnsaved> {
    let written = match phrase {
        Some(phrase) => write_guard(store, phrase.as_str()),
        None => write_unopenable_guard(store),
    };
    written.map_err(|_| GuardUnsaved)
}

/// Ejecuta `run` sin que ningún evento llegue al registro de diagnóstico.
pub(crate) fn silent<T>(run: impl FnOnce() -> T) -> T {
    // Un único registro mudo y permanente: mientras exista, `tracing` no decide
    // el interés de un punto de emisión nuevo por el hilo que lo estrena, y lo
    // que se estrene aquí dentro sigue registrándose fuera con normalidad.
    static QUIET: std::sync::OnceLock<tracing::Dispatch> = std::sync::OnceLock::new();
    let quiet =
        QUIET.get_or_init(|| tracing::Dispatch::new(tracing::subscriber::NoSubscriber::default()));
    tracing::dispatcher::with_default(quiet, run)
}

#[cfg(test)]
mod tests;
