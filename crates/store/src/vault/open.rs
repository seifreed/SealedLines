//! Creación y apertura: frase, carpeta privada, archivo, bloqueo y motor.
use super::{
    Failure, LOG_TARGET, Mode, Side, Vault, VaultError,
    error::{io_code, sql_code},
    lock_file,
    schema::Schema,
};
use crate::clock::Stopwatch;
use rusqlite::{Connection, OpenFlags};
use sealedlines_app::phrase::Phrase;
use std::{
    fs::{File, OpenOptions},
    io::ErrorKind,
    marker::PhantomData,
    path::{Path, PathBuf},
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
    let parent = path.parent().ok_or_else(|| {
        Failure::Parent {
            reason: "no_parent",
            kind: None,
        }
        .reported()
    })?;
    let metadata = std::fs::metadata(parent).map_err(|e| {
        Failure::Parent {
            reason: "metadata",
            kind: Some(e.kind()),
        }
        .reported()
    })?;
    if !metadata.is_dir() {
        return Err(Failure::Parent {
            reason: "not_directory",
            kind: None,
        }
        .reported());
    }
    #[cfg(windows)]
    crate::privacy::restrict(parent).map_err(|_| VaultError::Open)?;
    #[cfg(unix)]
    if !crate::privacy::is_private(&metadata) {
        return Err(Failure::Parent {
            reason: "permissions",
            kind: None,
        }
        .reported());
    }
    Ok(())
}

/// Extensión de la marca que acompaña a un almacén mientras se crea.
const UNFINISHED_EXTENSION: &str = "unfinished";
/// Lo que SQLite añade al nombre del almacén para su diario.
const JOURNAL_SUFFIX: &str = "-journal";

/// Marca de un almacén que se está creando: un archivo vacío que existe
/// desde antes de crear el del almacén hasta que queda terminado. Si el
/// proceso muere a mitad, la marca sigue ahí y dice que lo que hay con el
/// nombre del almacén no llegó a serlo.
fn unfinished_mark(store: &Path) -> PathBuf {
    store.with_added_extension(UNFINISHED_EXTENSION)
}

/// Hay un almacén terminado en `path`. Uno que una creación interrumpida
/// dejó a medias no lo es: se vuelve a crear. Lo que no se puede comprobar
/// (permiso denegado, una ruta que no se resuelve) no se da por ausente:
/// ofrecer crear un almacén donde quizá hay uno sería peor que ofrecer
/// abrirlo y decir que no se pudo.
pub(crate) fn store_exists(path: &Path) -> bool {
    let unfinished = unfinished_mark(path).try_exists().unwrap_or(false);
    path.try_exists().unwrap_or(true) && !unfinished
}

/// La creación del almacén de `mode` no pudo seguir por un fallo del disco.
fn create_failed(mode: Mode, error: VaultError) -> impl FnOnce(std::io::Error) -> VaultError {
    move |cause| {
        Failure::Create {
            mode,
            error,
            kind: Some(cause.kind()),
        }
        .reported()
    }
}

/// Crea un archivo que no debe existir, reservado a su usuario.
fn create_private(path: &Path) -> std::io::Result<()> {
    let mut options = OpenOptions::new();
    options.read(true).write(true).create_new(true);
    #[cfg(unix)]
    crate::privacy::owner_only(&mut options);
    options.open(path).map(drop)
}

/// Retira un archivo; que ya no esté no es un fallo.
fn remove_if_present(path: &Path) -> std::io::Result<()> {
    match std::fs::remove_file(path) {
        Err(error) if error.kind() != ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

/// Hace duradero lo que se creó o retiró en la carpeta de `path`: sin esto,
/// tras un corte de corriente la marca podría faltar junto a un almacén a
/// medias, o reaparecer junto a uno terminado.
fn sync_folder(path: &Path) -> std::io::Result<()> {
    #[cfg(unix)]
    if let Some(parent) = path.parent() {
        File::open(parent)?.sync_all()?;
    }
    #[cfg(not(unix))]
    let _ = path;
    Ok(())
}

/// Almacén que esta creación está dejando en el disco y que todavía no lo
/// es: su archivo y la marca que lo dice. Si la creación no llega a terminar,
/// el archivo se retira al soltarlo, y después la marca: un archivo a medias
/// haría creer que el almacén existe, no se podría abrir y ya no dejaría
/// crearlo. Si el proceso muere antes, queda la marca.
struct Unfinished<'a> {
    path: &'a Path,
    mark: PathBuf,
    finished: bool,
}
impl<'a> Unfinished<'a> {
    fn new(path: &'a Path, mark: PathBuf) -> Self {
        Self {
            path,
            mark,
            finished: false,
        }
    }
    /// El almacén quedó creado: se retira la marca y el archivo se conserva.
    /// Si la marca no se puede retirar la creación no ha terminado, porque
    /// con ella el almacén seguiría pasando por uno a medias.
    fn finish(&mut self) -> std::io::Result<()> {
        std::fs::remove_file(&self.mark)?;
        sync_folder(&self.mark)?;
        self.finished = true;
        Ok(())
    }
}
impl Drop for Unfinished<'_> {
    fn drop(&mut self) {
        if self.finished {
            return;
        }
        // La marca solo se retira si el archivo ya no está: mientras quede
        // algo con el nombre del almacén, debe seguir constando que no lo es.
        let removed = remove_if_present(self.path).and_then(|()| remove_if_present(&self.mark));
        if let Err(error) = removed {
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

/// Un almacén terminado ocupa `path`: no se crea otro encima.
fn refuse_existing(path: &Path, mode: Mode) -> Result<(), VaultError> {
    let taken = std::fs::symlink_metadata(path).is_ok();
    if taken && std::fs::symlink_metadata(unfinished_mark(path)).is_err() {
        return Err(create_failed(mode, VaultError::Exists)(
            ErrorKind::AlreadyExists.into(),
        ));
    }
    Ok(())
}

/// Crea el archivo del almacén sin sustituir nunca uno terminado, con el
/// bloqueo de sesión ya tomado. Lo que dejó una creación interrumpida (la
/// marca, y quizá un archivo a medias y su diario) se retira antes: nadie
/// llegó a recibir ese almacén. Lo entrega como almacén sin terminar: si
/// quien llama no lo da por creado, desaparece.
fn create_store_file(path: &Path, mode: Mode) -> Result<Unfinished<'_>, VaultError> {
    let failed = || create_failed(mode, VaultError::Open);
    refuse_existing(path, mode)?;
    let mark = unfinished_mark(path);
    if std::fs::symlink_metadata(&mark).is_ok() {
        let mut journal = path.as_os_str().to_owned();
        journal.push(JOURNAL_SUFFIX);
        remove_if_present(path).map_err(failed())?;
        remove_if_present(Path::new(&journal)).map_err(failed())?;
    } else {
        create_private(&mark).map_err(failed())?;
    }
    // Desde aquí la marca es de esta creación: se retira con ella.
    let unfinished = Unfinished::new(path, mark);
    #[cfg(windows)]
    crate::privacy::restrict(&unfinished.mark).map_err(|_| VaultError::Open)?;
    sync_folder(path).map_err(failed())?;
    create_private(path).map_err(|error| {
        let refused = if error.kind() == ErrorKind::AlreadyExists {
            VaultError::Exists
        } else {
            VaultError::Open
        };
        create_failed(mode, refused)(error)
    })?;
    #[cfg(windows)]
    crate::privacy::restrict(path).map_err(|_| VaultError::Open)?;
    Ok(unfinished)
}

/// Exige un archivo regular, no vacío y privado antes de entregarlo al motor.
fn check_store_file(path: &Path, mode: Mode) -> Result<(), VaultError> {
    let metadata = std::fs::symlink_metadata(path).map_err(|error| {
        Failure::Open {
            mode,
            reason: "metadata",
            error: VaultError::Open,
            evidence: Some(io_code(&error)),
        }
        .reported()
    })?;
    if !metadata.file_type().is_file() {
        return Err(Failure::Open {
            mode,
            reason: "not_regular",
            error: VaultError::Open,
            evidence: None,
        }
        .reported());
    }
    if std::fs::symlink_metadata(unfinished_mark(path)).is_ok() {
        return Err(Failure::Open {
            mode,
            reason: "unfinished",
            error: VaultError::Open,
            evidence: None,
        }
        .reported());
    }
    if metadata.len() == 0 {
        return Err(Failure::Open {
            mode,
            reason: "empty",
            error: VaultError::Open,
            evidence: None,
        }
        .reported());
    }
    #[cfg(windows)]
    crate::privacy::restrict(path).map_err(|_| VaultError::Open)?;
    #[cfg(unix)]
    if !crate::privacy::is_private(&metadata) {
        return Err(Failure::Open {
            mode,
            reason: "permissions",
            error: VaultError::Open,
            evidence: None,
        }
        .reported());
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
        return Err(Failure::Engine {
            step: "key",
            cause: None,
        }
        .reported());
    }
    let cipher_version: String = connection
        .pragma_query_value(None, "cipher_version", |r| r.get(0))
        .map_err(|e| {
            Failure::Engine {
                step: "cipher_version",
                cause: Some(&e),
            }
            .reported()
        })?;
    if cipher_version.is_empty() {
        return Err(Failure::Engine {
            step: "cipher_version",
            cause: None,
        }
        .reported());
    }
    Ok(())
}

/// Lo que SQLCipher responde a la primera lectura cifrada cuando la clave no
/// descifra el archivo.
const WRONG_KEY_EVIDENCE: &str = "NotADatabase";

/// La misma constancia y el mismo error que una frase que no abre el almacén,
/// para quien debe presentar así otro fallo.
pub(crate) fn refuse_as_wrong_phrase(mode: Mode) -> VaultError {
    Failure::Key {
        mode,
        evidence: WRONG_KEY_EVIDENCE,
    }
    .reported()
}

/// Constancia de un almacén abierto: su modo, el esquema con el que estaba
/// guardado y lo que tardó en abrirse.
fn announce_open(mode: Mode, stored: Schema, start: Stopwatch) {
    tracing::info!(
        target: LOG_TARGET,
        event_name = "vault.open",
        mode = mode.name(),
        version = stored.number(),
        duration_ms = start.elapsed_ms(),
        "Almacén abierto"
    );
}

/// La misma constancia que deja abrir un almacén que ya tiene el esquema
/// vigente, para quien entrega uno recién creado como un desbloqueo.
pub(crate) fn announce_current(mode: Mode, start: Stopwatch) {
    announce_open(mode, Schema::CURRENT, start);
}

impl<M: Side> Vault<M> {
    /// Crea un almacén nuevo en `path`, que no debe existir, cifrado con la
    /// frase, y lo entrega abierto. Si falla después de crear el archivo, lo
    /// retira: o queda un almacén completo o no queda nada. Y si el proceso
    /// muere a mitad, lo que queda lleva su marca: no pasa por un almacén y
    /// la siguiente creación lo sustituye.
    pub(crate) fn create(path: &Path, phrase: Phrase) -> Result<Self, VaultError> {
        let mode = M::MODE;
        let start = Stopwatch::start();
        private_parent(path)?;
        // Antes de pedir el bloqueo: un almacén que existe se dice aunque
        // otra sesión lo tenga abierto.
        refuse_existing(path, mode)?;
        let file = lock_file(path)?;
        // Se declara antes que el almacén: si algo falla, primero se cierra
        // la conexión y después se retira el archivo.
        let mut unfinished = create_store_file(path, mode)?;
        let mut vault = Self::connect(path, phrase.as_str(), file)?;
        let created = vault.initialize()?;
        vault.migrate(created)?;
        unfinished
            .finish()
            .map_err(create_failed(mode, VaultError::Open))?;
        vault.open = true;
        tracing::info!(
            target: LOG_TARGET,
            event_name = "vault.create",
            mode = mode.name(),
            schema_to = Schema::CURRENT.number(),
            duration_ms = start.elapsed_ms(),
            "Almacén creado"
        );
        Ok(vault)
    }

    /// Abre con su frase un almacén existente de este lado.
    pub(crate) fn unlock(path: &Path, phrase: Phrase) -> Result<Self, VaultError> {
        let mode = M::MODE;
        let start = Stopwatch::start();
        private_parent(path)?;
        check_store_file(path, mode)?;
        let file = lock_file(path)?;
        let mut vault = Self::connect(path, phrase.as_str(), file)?;
        let stored = vault.stored_schema()?;
        vault.check_identity()?;
        vault.migrate(stored)?;
        vault.open = true;
        announce_open(mode, stored, start);
        Ok(vault)
    }

    fn connect(path: &Path, phrase: &str, file: File) -> Result<Self, VaultError> {
        let mode = M::MODE;
        let connection = open_engine(path)?;
        require_cipher(&connection, phrase)?;
        // Primera lectura cifrada: falla igual con una frase incorrecta que con un
        // archivo dañado o ajeno; SQLCipher no permite distinguirlos.
        first_encrypted_read(&connection).map_err(|e| {
            Failure::Key {
                mode,
                evidence: sql_code(&e).as_str(),
            }
            .reported()
        })?;
        connection.execute_batch(SESSION_PRAGMAS).map_err(|e| {
            Failure::Engine {
                step: "pragmas",
                cause: Some(&e),
            }
            .reported()
        })?;
        Ok(Self {
            connection,
            _lock: file,
            side: PhantomData,
            open: false,
        })
    }
}
