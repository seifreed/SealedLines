//! Creación y apertura: frase, carpeta privada, archivo, bloqueo y motor.
use super::{
    Failure, LOG_TARGET, Mode, Vault, VaultError,
    error::{io_code, sql_code},
    lock_file,
    schema::SCHEMA_VERSION,
};
use rusqlite::{Connection, OpenFlags};
use sealedlines_app::phrase::Phrase;
use sealedlines_protocol::metrics::Stopwatch;
use std::{
    fs::{File, OpenOptions},
    path::Path,
};

/// Lectura que solo prospera si la clave descifra el archivo.
const FIRST_ENCRYPTED_READ: &str = "SELECT count(*) FROM sqlite_master";
const SESSION_PRAGMAS: &str = "PRAGMA foreign_keys=ON; PRAGMA temp_store=MEMORY; PRAGMA journal_mode=DELETE; PRAGMA synchronous=FULL; PRAGMA secure_delete=ON; PRAGMA cipher_memory_security=ON;";

/// Entrega la frase al motor. El llamante mantiene vivas conexión y frase;
/// SQLCipher copia la clave antes de retornar.
pub(crate) fn apply_key(connection: &Connection, phrase: &str) -> bool {
    let Ok(length) = i32::try_from(phrase.len()) else {
        return false;
    };
    // SAFETY: `connection` está viva durante la llamada, así que su manejador es
    // válido; el puntero y `length` describen el búfer de `phrase`, que sigue
    // prestado hasta que la función retorna, y SQLCipher copia la clave sin
    // conservar el puntero.
    let status =
        unsafe { rusqlite::ffi::sqlite3_key(connection.handle(), phrase.as_ptr().cast(), length) };
    status == rusqlite::ffi::SQLITE_OK
}

fn first_encrypted_read(connection: &Connection) -> rusqlite::Result<u32> {
    connection.query_row(FIRST_ENCRYPTED_READ, [], |r| r.get::<_, u32>(0))
}

/// Abre en solo lectura y comprueba, sin registrar nada, si la frase descifra
/// el archivo. No distingue frase incorrecta de archivo ilegible.
pub(crate) fn phrase_opens(path: &Path, phrase: &str) -> bool {
    if !std::fs::symlink_metadata(path).is_ok_and(|m| m.file_type().is_file()) {
        return false;
    }
    let Ok(connection) = Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    ) else {
        return false;
    };
    apply_key(&connection, phrase) && first_encrypted_read(&connection).is_ok()
}

fn private_parent(path: &Path) -> Result<(), VaultError> {
    let parent = path
        .parent()
        .ok_or_else(|| Failure::parent("no_parent", None).reported())?;
    let metadata = std::fs::metadata(parent)
        .map_err(|e| Failure::parent("metadata", Some(e.kind())).reported())?;
    if !metadata.is_dir() {
        return Err(Failure::parent("not_directory", None).reported());
    }
    #[cfg(windows)]
    crate::privacy::restrict(parent).map_err(|_| VaultError::Open)?;
    #[cfg(unix)]
    if !crate::privacy::is_private(&metadata) {
        return Err(Failure::parent("permissions", None).reported());
    }
    Ok(())
}

/// Archivo de almacén que esta creación acaba de dejar en el disco y que
/// todavía no es un almacén. Si la creación no llega a terminar, se retira al
/// soltarlo: un archivo a medias haría creer que el almacén existe, no se
/// podría abrir y ya no dejaría crearlo.
struct Unfinished<'a> {
    path: &'a Path,
    finished: bool,
}
impl<'a> Unfinished<'a> {
    fn new(path: &'a Path) -> Self {
        Self {
            path,
            finished: false,
        }
    }
    /// El almacén quedó creado: el archivo se conserva.
    fn finish(mut self) {
        self.finished = true;
    }
}
impl Drop for Unfinished<'_> {
    fn drop(&mut self) {
        if self.finished {
            return;
        }
        if let Err(error) = std::fs::remove_file(self.path) {
            tracing::error!(
                target: LOG_TARGET,
                event_name = "vault.create_rollback_failed",
                error_code = VaultError::Open.code(),
                error_type = io_code(&error).as_str(),
                "No se pudo retirar el archivo de un almacén que no llegó a crearse"
            );
        }
    }
}

/// Crea el archivo del almacén sin sustituir nunca uno existente. Lo entrega
/// como almacén sin terminar: si quien llama no lo da por creado, desaparece.
fn create_store_file(path: &Path, mode: Mode) -> Result<Unfinished<'_>, VaultError> {
    let mut options = OpenOptions::new();
    options.read(true).write(true).create_new(true);
    #[cfg(unix)]
    crate::privacy::owner_only(&mut options);
    let file = options.open(path).map_err(|error| {
        let kind = error.kind();
        let result = if kind == std::io::ErrorKind::AlreadyExists {
            VaultError::Exists
        } else {
            VaultError::Open
        };
        Failure::create(mode, result, Some(kind)).reported()
    })?;
    drop(file);
    let unfinished = Unfinished::new(path);
    #[cfg(windows)]
    crate::privacy::restrict(path).map_err(|_| VaultError::Open)?;
    Ok(unfinished)
}

/// Exige un archivo regular, no vacío y privado antes de entregarlo al motor.
fn check_store_file(path: &Path, mode: Mode) -> Result<(), VaultError> {
    let metadata = std::fs::symlink_metadata(path).map_err(|error| {
        Failure::open(mode, "metadata", VaultError::Open, Some(io_code(&error))).reported()
    })?;
    if !metadata.file_type().is_file() {
        return Err(Failure::open(mode, "not_regular", VaultError::Open, None).reported());
    }
    if metadata.len() == 0 {
        return Err(Failure::open(mode, "empty", VaultError::Open, None).reported());
    }
    #[cfg(windows)]
    crate::privacy::restrict(path).map_err(|_| VaultError::Open)?;
    #[cfg(unix)]
    if !crate::privacy::is_private(&metadata) {
        return Err(Failure::open(mode, "permissions", VaultError::Open, None).reported());
    }
    Ok(())
}

fn open_engine(path: &Path) -> Result<Connection, VaultError> {
    Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .map_err(|e| {
        tracing::error!(
            target: LOG_TARGET,
            event_name = "vault.engine",
            step = "open",
            error_code = VaultError::Open.code(),
            error_type = sql_code(&e).as_str(),
            "El motor no pudo abrir el archivo del almacén"
        );
        VaultError::Open
    })
}

/// Entrega la frase y comprueba que el motor cifra de verdad: un SQLite sin
/// SQLCipher no informa de ninguna versión de cifrado.
fn require_cipher(connection: &Connection, phrase: &str) -> Result<(), VaultError> {
    if !apply_key(connection, phrase) {
        return Err(Failure::engine("key", None).reported());
    }
    let cipher_version: String = connection
        .pragma_query_value(None, "cipher_version", |r| r.get(0))
        .map_err(|e| Failure::engine("cipher_version", Some(&e)).reported())?;
    if cipher_version.is_empty() {
        return Err(Failure::engine("cipher_version", None).reported());
    }
    Ok(())
}

impl Vault {
    /// Crea un almacén nuevo en `path`, que no debe existir, cifrado con la
    /// frase, y lo entrega abierto. Si falla después de crear el archivo, lo
    /// retira: o queda un almacén completo o no queda nada.
    pub(crate) fn create(path: &Path, mode: Mode, phrase: Phrase) -> Result<Self, VaultError> {
        let start = sealedlines_protocol::metrics::start();
        private_parent(path)?;
        // Se declara antes que el almacén: si algo falla, primero se cierra
        // la conexión y después se retira el archivo.
        let unfinished = create_store_file(path, mode)?;
        let file = lock_file(path)?;
        let mut vault = Self::connect(path, mode, phrase.as_str(), file)?;
        vault.initialize()?;
        vault.migrate()?;
        unfinished.finish();
        vault.open = true;
        tracing::info!(
            target: LOG_TARGET,
            event_name = "vault.create",
            mode = mode.name(),
            schema_to = SCHEMA_VERSION,
            duration_ms = start.elapsed_ms(),
            "Almacén creado"
        );
        Ok(vault)
    }

    /// Abre con su frase un almacén existente del modo dado.
    pub(crate) fn unlock(path: &Path, mode: Mode, phrase: Phrase) -> Result<Self, VaultError> {
        let start = sealedlines_protocol::metrics::start();
        private_parent(path)?;
        check_store_file(path, mode)?;
        let file = lock_file(path)?;
        let mut vault = Self::connect(path, mode, phrase.as_str(), file)?;
        let version = vault.supported_version()?;
        vault.check_identity()?;
        vault.migrate()?;
        vault.open = true;
        vault.announce_open(version, start);
        Ok(vault)
    }

    fn announce_open(&self, version: u32, start: Stopwatch) {
        tracing::info!(
            target: LOG_TARGET,
            event_name = "vault.open",
            mode = self.mode.name(),
            version,
            duration_ms = start.elapsed_ms(),
            "Almacén abierto"
        );
    }

    /// Constancia de apertura de un almacén con el esquema vigente.
    pub(crate) fn announce_current(&self, start: Stopwatch) {
        self.announce_open(SCHEMA_VERSION, start);
    }

    fn connect(path: &Path, mode: Mode, phrase: &str, file: File) -> Result<Self, VaultError> {
        let connection = open_engine(path)?;
        require_cipher(&connection, phrase)?;
        // Primera lectura cifrada: falla igual con una frase incorrecta que con un
        // archivo dañado o ajeno; SQLCipher no permite distinguirlos.
        first_encrypted_read(&connection)
            .map_err(|e| Failure::key(mode, sql_code(&e).as_str()).reported())?;
        connection
            .execute_batch(SESSION_PRAGMAS)
            .map_err(|e| Failure::engine("pragmas", Some(&e)).reported())?;
        Ok(Self {
            connection,
            _lock: file,
            mode,
            open: false,
        })
    }
}
