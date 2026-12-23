//! Almacenes independientes con SQLCipher real. Nunca hay recuperación en claro.
use crate::{SourceCase, ViewerCase};
use rusqlite::{Connection, OpenFlags, OptionalExtension};
use std::{
    fs::{File, OpenOptions},
    path::Path,
    time::Instant,
};
use zeroize::Zeroizing;

// Los procesos del harness no deben heredar fugazmente bloqueos de otras pruebas.
#[cfg(test)]
pub(crate) static TEST_LOCK: TestLock = TestLock(std::sync::Mutex::new(()));

/// Serializa las pruebas que abren almacenes. Al primer uso deja además un
/// registro `tracing` vacío y permanente: tracing-core, mientras solo ha visto
/// un registro vivo, fija el interés de un punto de emisión nuevo con el
/// registro del hilo que lo estrena, y si ese hilo no captura el punto queda
/// desactivado para la prueba que sí captura en otro hilo (se perdía
/// `issuance.created` a nivel INFO). Con dos registros vivos ese atajo no se usa.
#[cfg(test)]
pub(crate) struct TestLock(std::sync::Mutex<()>);
#[cfg(test)]
impl TestLock {
    pub(crate) fn lock(&self) -> std::sync::LockResult<std::sync::MutexGuard<'_, ()>> {
        static ANCHOR: std::sync::OnceLock<tracing::Dispatch> = std::sync::OnceLock::new();
        ANCHOR.get_or_init(|| tracing::Dispatch::new(tracing::subscriber::NoSubscriber::default()));
        self.0.lock()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Source,
    Viewer,
}
impl Mode {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Source => "source",
            Self::Viewer => "viewer",
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VaultError {
    Phrase,
    Exists,
    Open,
    Engine,
    Mode,
    Locked,
    Write,
    /// El borrado no se completó y puede quedar material que aún se abre.
    Wipe,
    /// El contenido quedó destruido, pero no se pudieron eliminar todos los archivos.
    WipeResidue,
}
impl VaultError {
    /// Código estable para diagnóstico; no contiene datos del usuario.
    pub fn code(self) -> &'static str {
        match self {
            Self::Phrase => "VAULT_PHRASE",
            Self::Exists => "VAULT_EXISTS",
            Self::Open => "VAULT_OPEN",
            Self::Engine => "VAULT_ENGINE",
            Self::Mode => "VAULT_MODE",
            Self::Locked => "VAULT_LOCKED",
            Self::Write => "VAULT_WRITE",
            Self::Wipe => "VAULT_WIPE",
            Self::WipeResidue => "VAULT_WIPE_RESIDUE",
        }
    }
}
impl std::fmt::Display for VaultError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Phrase => "Revisa la frase y su confirmación (15 caracteres a 512 bytes)",
            Self::Exists => "El almacén ya existe. No se ha sustituido",
            Self::Open => "No se puede abrir el almacén",
            Self::Engine => "El cifrado local no está disponible",
            Self::Mode => "El almacén pertenece a otro modo",
            Self::Locked => "El almacén está abierto en otra sesión",
            Self::Write => "No se pudo guardar la operación",
            Self::Wipe => {
                "No se pudo completar el borrado. El almacén puede seguir en este equipo. Vuelve a intentarlo"
            }
            Self::WipeResidue => {
                "El almacén ya no se puede abrir, pero quedan archivos sin eliminar en la carpeta de datos. Vuelve a intentarlo o elimínalos a mano"
            }
        })
    }
}
impl std::error::Error for VaultError {}

/// Versión del esquema que deja `migrate`.
const SCHEMA_VERSION: u32 = 3;

fn elapsed_ms(start: Instant) -> u64 {
    u64::try_from(start.elapsed().as_millis()).unwrap_or(u64::MAX)
}

/// Única evidencia admitida de un fallo de SQLite: su código de resultado.
/// El texto del error puede citar rutas o valores y nunca se registra.
fn sql_code(error: &rusqlite::Error) -> String {
    match error {
        rusqlite::Error::QueryReturnedNoRows => "NoRows".into(),
        // Error al preparar la sentencia: se conserva el código, nunca el SQL.
        rusqlite::Error::SqlInputError { error, .. } => format!("{:?}", error.code),
        other => other
            .sqlite_error_code()
            .map_or_else(|| "Other".into(), |code| format!("{code:?}")),
    }
}

/// Deja constancia una sola vez del fallo de escritura y conserva el error tipado.
/// Una restricción incumplida es un rechazo previsto; el resto indica un defecto
/// o un problema del soporte (disco lleno, E/S, corrupción).
fn write_failed(step: &'static str, error: &rusqlite::Error) -> VaultError {
    let code = sql_code(error);
    if error.sqlite_error_code() == Some(rusqlite::ErrorCode::ConstraintViolation) {
        tracing::warn!(
            event_name = "vault.write_failed",
            step,
            error_code = VaultError::Write.code(),
            error_type = code.as_str(),
            "El almacén rechazó la escritura por una restricción"
        );
    } else {
        tracing::error!(
            event_name = "vault.write_failed",
            step,
            error_code = VaultError::Write.code(),
            error_type = code.as_str(),
            "Fallo de escritura en el almacén"
        );
    }
    VaultError::Write
}

fn read_failed(step: &'static str, error: &rusqlite::Error) -> VaultError {
    tracing::error!(
        event_name = "vault.read_failed",
        step,
        error_code = VaultError::Open.code(),
        error_type = sql_code(error).as_str(),
        "Fallo de lectura en el almacén"
    );
    VaultError::Open
}

/// El estado del caso no pudo prepararse para guardarlo: defecto interno.
fn encode_failed(step: &'static str, cause: Option<crate::Error>) -> VaultError {
    tracing::error!(
        event_name = "vault.encode_failed",
        step,
        error_code = cause.map(crate::Error::code),
        "No se pudo preparar el estado del caso para guardarlo"
    );
    VaultError::Write
}

/// El estado guardado no corresponde a lo que el almacén dice contener.
fn integrity_failure(step: &'static str) -> VaultError {
    tracing::error!(
        event_name = "vault.integrity_failure",
        step,
        "El estado guardado del caso no supera la comprobación de integridad"
    );
    VaultError::Open
}

/// El estado guardado no se pudo restaurar. Quien restaura ya dejó el error con
/// el paso exacto (`case.restore_failed`); aquí solo consta que el almacén lo
/// vio, para no contar dos errores por un mismo fallo.
fn restore_rejected(cause: crate::Error) -> VaultError {
    tracing::debug!(
        event_name = "vault.integrity_failure",
        step = "restore",
        error_code = cause.code(),
        "El estado guardado del caso no se pudo restaurar"
    );
    VaultError::Open
}

fn create_rejected(mode: Mode, error: VaultError, kind: Option<std::io::ErrorKind>) -> VaultError {
    tracing::warn!(
        event_name = "vault.create_rejected",
        mode = mode.name(),
        error_code = error.code(),
        error_type = kind.map(tracing::field::debug),
        "No se ha creado el almacén"
    );
    error
}

fn open_rejected(
    mode: Mode,
    reason: &'static str,
    error: VaultError,
    evidence: Option<String>,
) -> VaultError {
    tracing::warn!(
        event_name = "vault.open_rejected",
        mode = mode.name(),
        reason,
        error_code = error.code(),
        error_type = evidence.as_deref(),
        "No se ha abierto el almacén"
    );
    error
}

/// Primera lectura cifrada fallida. La misma constancia sirve para una frase
/// incorrecta y para cualquier otro motivo por el que el almacén no se abre.
pub(crate) fn key_rejected(mode: Mode, evidence: &str) -> VaultError {
    tracing::warn!(
        event_name = "vault.key_rejected",
        mode = mode.name(),
        error_code = VaultError::Open.code(),
        error_type = evidence,
        "Frase incorrecta o almacén ilegible"
    );
    VaultError::Open
}

/// Entrega la frase al motor. El llamante mantiene vivas conexión y frase;
/// SQLCipher copia la clave antes de retornar.
pub(crate) fn apply_key(connection: &Connection, phrase: &str) -> bool {
    let status = unsafe {
        rusqlite::ffi::sqlite3_key(
            connection.handle(),
            phrase.as_ptr().cast(),
            phrase.len() as i32,
        )
    };
    status == rusqlite::ffi::SQLITE_OK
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
    apply_key(&connection, phrase)
        && connection
            .query_row("SELECT count(*) FROM sqlite_master", [], |r| {
                r.get::<_, u32>(0)
            })
            .is_ok()
}

fn engine_failed(step: &'static str, error: Option<&rusqlite::Error>) -> VaultError {
    tracing::error!(
        event_name = "vault.engine",
        step,
        error_code = VaultError::Engine.code(),
        error_type = error.map(sql_code).as_deref(),
        "El motor de cifrado local no responde como se espera"
    );
    VaultError::Engine
}

pub struct Vault {
    connection: Connection,
    _lock: File,
    mode: Mode,
    cipher_version: String,
    // Solo un almacén que llegó a entregarse abierto anuncia su cierre.
    open: bool,
}
impl Drop for Vault {
    fn drop(&mut self) {
        if self.open {
            tracing::info!(
                event_name = "vault.close",
                mode = self.mode.name(),
                "Almacén cerrado"
            );
        }
    }
}
impl Vault {
    pub fn create(
        path: &Path,
        mode: Mode,
        phrase: Zeroizing<String>,
        confirmation: Zeroizing<String>,
    ) -> Result<Self, VaultError> {
        let start = Instant::now();
        validate_phrase(&phrase).map_err(|error| create_rejected(mode, error, None))?;
        if phrase.as_str() != confirmation.as_str() {
            return Err(create_rejected(mode, VaultError::Phrase, None));
        }
        private_parent(path)?;
        let mut options = OpenOptions::new();
        options.read(true).write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let file = options.open(path).map_err(|error| {
            let kind = error.kind();
            let result = if kind == std::io::ErrorKind::AlreadyExists {
                VaultError::Exists
            } else {
                VaultError::Open
            };
            create_rejected(mode, result, Some(kind))
        })?;
        drop(file);
        #[cfg(windows)]
        crate::privacy::restrict(path).map_err(|_| VaultError::Open)?;
        let file = lock_file(path)?;
        let mut vault = Self::connect(path, mode, &phrase, file)?;
        let transaction = vault
            .connection
            .transaction()
            .map_err(|e| write_failed("create_begin", &e))?;
        transaction.execute_batch("CREATE TABLE meta (id INTEGER PRIMARY KEY CHECK(id=1), marker TEXT NOT NULL, mode TEXT NOT NULL); PRAGMA user_version=1;").map_err(|e| write_failed("create_schema", &e))?;
        transaction
            .execute(
                "INSERT INTO meta VALUES (1, 'sealedlines-vault', ?1)",
                [mode.name()],
            )
            .map_err(|e| write_failed("create_meta", &e))?;
        transaction
            .commit()
            .map_err(|e| write_failed("create_commit", &e))?;
        vault.migrate()?;
        vault.open = true;
        tracing::info!(
            event_name = "vault.create",
            mode = mode.name(),
            schema_to = SCHEMA_VERSION,
            duration_ms = elapsed_ms(start),
            "Almacén creado"
        );
        Ok(vault)
    }
    pub fn unlock(path: &Path, mode: Mode, phrase: Zeroizing<String>) -> Result<Self, VaultError> {
        let start = Instant::now();
        validate_phrase(&phrase).map_err(|error| open_rejected(mode, "phrase", error, None))?;
        private_parent(path)?;
        let metadata = std::fs::symlink_metadata(path).map_err(|error| {
            open_rejected(
                mode,
                "metadata",
                VaultError::Open,
                Some(format!("{:?}", error.kind())),
            )
        })?;
        if !metadata.file_type().is_file() {
            return Err(open_rejected(mode, "not_regular", VaultError::Open, None));
        }
        if metadata.len() == 0 {
            return Err(open_rejected(mode, "empty", VaultError::Open, None));
        }
        #[cfg(windows)]
        crate::privacy::restrict(path).map_err(|_| VaultError::Open)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            if metadata.permissions().mode() & 0o077 != 0 {
                return Err(open_rejected(mode, "permissions", VaultError::Open, None));
            }
        }
        let file = lock_file(path)?;
        let mut vault = Self::connect(path, mode, &phrase, file)?;
        let version: u32 = vault
            .connection
            .pragma_query_value(None, "user_version", |r| r.get(0))
            .map_err(|e| open_rejected(mode, "version", VaultError::Open, Some(sql_code(&e))))?;
        if !matches!(version, 1..=SCHEMA_VERSION) {
            tracing::warn!(
                event_name = "vault.open_rejected",
                mode = mode.name(),
                reason = "version",
                version,
                error_code = VaultError::Open.code(),
                "No se ha abierto el almacén"
            );
            return Err(VaultError::Open);
        }
        let (marker, stored_mode): (String, String) = vault
            .connection
            .query_row("SELECT marker, mode FROM meta WHERE id=1", [], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })
            .map_err(|e| open_rejected(mode, "marker", VaultError::Open, Some(sql_code(&e))))?;
        if marker != "sealedlines-vault" {
            return Err(open_rejected(mode, "marker", VaultError::Open, None));
        }
        if stored_mode != mode.name() {
            return Err(open_rejected(mode, "mode", VaultError::Mode, None));
        }
        vault.migrate()?;
        vault.open = true;
        vault.announce_open(version, start);
        Ok(vault)
    }
    fn announce_open(&self, version: u32, start: Instant) {
        tracing::info!(
            event_name = "vault.open",
            mode = self.mode.name(),
            version,
            duration_ms = elapsed_ms(start),
            "Almacén abierto"
        );
    }
    /// Constancia de apertura de un almacén con el esquema vigente.
    pub(crate) fn announce_current(&self, start: Instant) {
        self.announce_open(SCHEMA_VERSION, start);
    }
    fn migrate(&mut self) -> Result<(), VaultError> {
        let start = Instant::now();
        let failed = |step: &'static str, from: Option<u32>, error: &rusqlite::Error| {
            tracing::error!(
                event_name = "vault.migrate_failed",
                step,
                schema_from = from,
                schema_to = SCHEMA_VERSION,
                error_type = sql_code(error).as_str(),
                "No se pudo actualizar el esquema del almacén; no se ha cambiado nada"
            );
        };
        let version: u32 = self
            .connection
            .pragma_query_value(None, "user_version", |r| r.get(0))
            .map_err(|e| {
                failed("version", None, &e);
                VaultError::Open
            })?;
        if version == SCHEMA_VERSION {
            return Ok(());
        }
        if !matches!(version, 1 | 2) {
            tracing::error!(
                event_name = "vault.migrate_failed",
                step = "version",
                schema_from = version,
                schema_to = SCHEMA_VERSION,
                "Versión de esquema no admitida"
            );
            return Err(VaultError::Open);
        }
        let tx = self.connection.transaction().map_err(|e| {
            failed("begin", Some(version), &e);
            VaultError::Write
        })?;
        if version == 1 {
            tx.execute_batch("CREATE TABLE cases (receipt_id TEXT PRIMARY KEY NOT NULL, label TEXT UNIQUE, revision INTEGER NOT NULL CHECK(revision>=0), state BLOB NOT NULL);").map_err(|e| {
                failed("cases", Some(version), &e);
                VaultError::Write
            })?;
        }
        tx.execute_batch("CREATE TABLE outbox (receipt_id TEXT NOT NULL REFERENCES cases(receipt_id) ON DELETE CASCADE, operation_id TEXT NOT NULL, bytes BLOB NOT NULL, written INTEGER NOT NULL DEFAULT 0 CHECK(written IN (0,1)), PRIMARY KEY(receipt_id,operation_id)); PRAGMA user_version=3;").map_err(|e| {
            failed("outbox", Some(version), &e);
            VaultError::Write
        })?;
        tx.commit().map_err(|e| {
            failed("commit", Some(version), &e);
            VaultError::Write
        })?;
        tracing::info!(
            event_name = "vault.migrate",
            schema_from = version,
            schema_to = SCHEMA_VERSION,
            duration_ms = elapsed_ms(start),
            "Esquema del almacén actualizado"
        );
        Ok(())
    }
    pub fn save_source(&mut self, case: &SourceCase) -> Result<(), VaultError> {
        self.require(Mode::Source)?;
        let state = case
            .snapshot()
            .map_err(|e| encode_failed("snapshot", Some(e)))?;
        self.save(
            case.receipt_id(),
            Some(case.recipient_label()),
            case.revision(),
            &state,
            None,
        )
    }
    pub fn save_viewer(&mut self, case: &ViewerCase) -> Result<(), VaultError> {
        self.require(Mode::Viewer)?;
        let state = case
            .snapshot()
            .map_err(|e| encode_failed("snapshot", Some(e)))?;
        self.save(case.receipt_id(), None, case.revision(), &state, None)
    }
    pub(crate) fn require(&self, mode: Mode) -> Result<(), VaultError> {
        if self.mode != mode {
            tracing::warn!(
                event_name = "vault.mode_mismatch",
                mode = self.mode.name(),
                error_code = VaultError::Mode.code(),
                "La operación pertenece al otro modo del almacén"
            );
            return Err(VaultError::Mode);
        }
        Ok(())
    }
    fn save(
        &mut self,
        id: &str,
        label: Option<&str>,
        revision: u64,
        state: &[u8],
        operation: Option<(&str, &[u8])>,
    ) -> Result<(), VaultError> {
        let revision = i64::try_from(revision).map_err(|_| encode_failed("revision", None))?;
        let tx = self
            .connection
            .transaction()
            .map_err(|e| write_failed("begin", &e))?;
        let old: Option<(i64, Vec<u8>)> = tx
            .query_row(
                "SELECT revision,state FROM cases WHERE receipt_id=?1",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .map_err(|e| write_failed("read_case", &e))?;
        if let Some((old_revision, old_state)) = old {
            let old_state = Zeroizing::new(old_state);
            if !(old_revision == revision && old_state.as_slice() == state)
                && old_revision.checked_add(1) != Some(revision)
            {
                tracing::warn!(
                    event_name = "vault.stale_write",
                    revision,
                    error_code = VaultError::Write.code(),
                    "Escritura obsoleta rechazada: el caso cambió desde que se cargó"
                );
                return Err(VaultError::Write);
            }
        }
        tx.execute("INSERT INTO cases VALUES (?1,?2,?3,?4) ON CONFLICT(receipt_id) DO UPDATE SET label=excluded.label,revision=excluded.revision,state=excluded.state",
            rusqlite::params![id,label,revision,state]).map_err(|e| write_failed("write_case", &e))?;
        if let Some((operation, bytes)) = operation {
            let existing: Option<Vec<u8>> = tx
                .query_row(
                    "SELECT bytes FROM outbox WHERE receipt_id=?1 AND operation_id=?2",
                    [id, operation],
                    |r| r.get(0),
                )
                .optional()
                .map_err(|e| write_failed("read_outbox", &e))?;
            if existing.as_ref().is_some_and(|b| b != bytes) {
                tracing::error!(
                    event_name = "outbox.conflict",
                    revision,
                    error_code = VaultError::Write.code(),
                    "La salida reservada para esta operación difiere de la nueva"
                );
                return Err(VaultError::Write);
            }
            tx.execute(
                "INSERT OR IGNORE INTO outbox(receipt_id,operation_id,bytes) VALUES (?1,?2,?3)",
                rusqlite::params![id, operation, bytes],
            )
            .map_err(|e| write_failed("write_outbox", &e))?;
        }
        tx.commit().map_err(|e| write_failed("commit", &e))?;
        tracing::debug!(
            event_name = "vault.save",
            revision,
            bytes = state.len(),
            "Caso guardado"
        );
        Ok(())
    }
    pub(crate) fn reserve_source(
        &mut self,
        case: &SourceCase,
        request: Option<&str>,
    ) -> Result<String, VaultError> {
        self.require(Mode::Source)?;
        let state = case
            .snapshot()
            .map_err(|e| encode_failed("snapshot", Some(e)))?;
        let bytes = case
            .retry_export(request)
            .map_err(|e| encode_failed("export", Some(e)))?;
        let operation = request.unwrap_or("initial");
        self.save(
            case.receipt_id(),
            Some(case.recipient_label()),
            case.revision(),
            &state,
            Some((operation, &bytes)),
        )?;
        tracing::debug!(
            event_name = "outbox.reserve",
            kind = if request.is_some() {
                "grant"
            } else {
                "initial"
            },
            revision = case.revision(),
            bytes = bytes.len(),
            "Salida reservada antes de escribir el archivo"
        );
        Ok(operation.into())
    }
    pub(crate) fn reserve_request(
        &mut self,
        case: &ViewerCase,
        position: u16,
    ) -> Result<String, VaultError> {
        self.require(Mode::Viewer)?;
        let state = case
            .snapshot()
            .map_err(|e| encode_failed("snapshot", Some(e)))?;
        let bytes = case
            .request_bytes(position)
            .map_err(|e| encode_failed("request", Some(e)))?;
        let envelope = crate::read_document(crate::Document::Envelope, bytes)
            .map_err(|e| encode_failed("envelope", Some(e)))?;
        let operation = envelope["requestId"]
            .as_str()
            .ok_or_else(|| encode_failed("request_id", None))?;
        self.save(
            case.receipt_id(),
            None,
            case.revision(),
            &state,
            Some((operation, bytes)),
        )?;
        tracing::debug!(
            event_name = "outbox.reserve",
            kind = "request",
            revision = case.revision(),
            bytes = bytes.len(),
            "Salida reservada antes de escribir el archivo"
        );
        Ok(operation.into())
    }
    pub(crate) fn outbox(&self, id: &str, operation: &str) -> Result<Vec<u8>, VaultError> {
        let bytes: Vec<u8> = self
            .connection
            .query_row(
                "SELECT bytes FROM outbox WHERE receipt_id=?1 AND operation_id=?2",
                [id, operation],
                |r| r.get(0),
            )
            .map_err(|e| {
                if matches!(e, rusqlite::Error::QueryReturnedNoRows) {
                    tracing::warn!(
                        event_name = "outbox.not_found",
                        error_code = VaultError::Open.code(),
                        "No hay una salida reservada para esa operación"
                    );
                    VaultError::Open
                } else {
                    read_failed("outbox", &e)
                }
            })?;
        tracing::debug!(
            event_name = "outbox.read",
            bytes = bytes.len(),
            "Salida reservada leída"
        );
        Ok(bytes)
    }
    pub(crate) fn mark_written(&mut self, id: &str, operation: &str) -> Result<(), VaultError> {
        let changed = self
            .connection
            .execute(
                "UPDATE outbox SET written=1 WHERE receipt_id=?1 AND operation_id=?2",
                [id, operation],
            )
            .map_err(|e| write_failed("mark_written", &e))?;
        if changed != 1 {
            tracing::error!(
                event_name = "outbox.mark_failed",
                rows = changed,
                error_code = VaultError::Write.code(),
                "La salida no pudo marcarse como escrita"
            );
            return Err(VaultError::Write);
        }
        tracing::debug!(
            event_name = "outbox.mark_written",
            "Salida marcada como escrita"
        );
        Ok(())
    }
    fn load(&self, id: &str) -> Result<(u64, Zeroizing<Vec<u8>>), VaultError> {
        let (revision, bytes): (i64, Vec<u8>) = self
            .connection
            .query_row(
                "SELECT revision,state FROM cases WHERE receipt_id=?1",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .map_err(|e| {
                if matches!(e, rusqlite::Error::QueryReturnedNoRows) {
                    tracing::warn!(
                        event_name = "case.not_found",
                        mode = self.mode.name(),
                        error_code = VaultError::Open.code(),
                        "El caso pedido no está en el almacén"
                    );
                    VaultError::Open
                } else {
                    read_failed("case", &e)
                }
            })?;
        let bytes = Zeroizing::new(bytes);
        Ok((
            u64::try_from(revision).map_err(|_| integrity_failure("revision"))?,
            bytes,
        ))
    }
    fn loaded(&self, revision: u64, bytes: usize) {
        tracing::debug!(
            event_name = "case.load",
            mode = self.mode.name(),
            revision,
            bytes,
            "Caso cargado"
        );
    }
    pub fn load_source(&self, id: &str) -> Result<SourceCase, VaultError> {
        self.require(Mode::Source)?;
        let (revision, bytes) = self.load(id)?;
        let case = {
            // El caso de origen reutiliza la verificación de entregas: aquí
            // comprueba estado propio, no un archivo ajeno.
            let _stored = crate::viewer::stored_scope();
            SourceCase::restore(&bytes).map_err(restore_rejected)?
        };
        if case.receipt_id() != id {
            return Err(integrity_failure("id"));
        }
        if case.revision() != revision {
            return Err(integrity_failure("revision"));
        }
        self.loaded(revision, bytes.len());
        Ok(case)
    }
    pub fn load_viewer(&self, id: &str) -> Result<ViewerCase, VaultError> {
        self.require(Mode::Viewer)?;
        let (revision, bytes) = self.load(id)?;
        let case = ViewerCase::restore(&bytes).map_err(restore_rejected)?;
        if case.receipt_id() != id {
            return Err(integrity_failure("id"));
        }
        if case.revision() != revision {
            return Err(integrity_failure("revision"));
        }
        self.loaded(revision, bytes.len());
        Ok(case)
    }
    pub fn list_cases(&self, page: usize) -> Result<Vec<String>, VaultError> {
        let offset = page
            .checked_mul(100)
            .and_then(|n| i64::try_from(n).ok())
            .ok_or(VaultError::Open)?;
        let mut statement = self
            .connection
            .prepare("SELECT receipt_id FROM cases ORDER BY receipt_id LIMIT 100 OFFSET ?1")
            .map_err(|e| read_failed("list_cases", &e))?;
        let cases: Vec<String> = statement
            .query_map([offset], |r| r.get(0))
            .map_err(|e| read_failed("list_cases", &e))?
            .collect::<Result<_, _>>()
            .map_err(|e| read_failed("list_cases", &e))?;
        tracing::trace!(
            event_name = "case.list",
            page,
            count = cases.len(),
            "Casos enumerados"
        );
        Ok(cases)
    }
    pub(crate) fn operations(&self, id: &str) -> Result<Vec<(String, bool)>, VaultError> {
        let mut query = self
            .connection
            .prepare(
                "SELECT operation_id,written FROM outbox WHERE receipt_id=?1 ORDER BY operation_id",
            )
            .map_err(|e| read_failed("operations", &e))?;
        let operations: Vec<(String, bool)> = query
            .query_map([id], |r| Ok((r.get(0)?, r.get(1)?)))
            .map_err(|e| read_failed("operations", &e))?
            .collect::<Result<_, _>>()
            .map_err(|e| read_failed("operations", &e))?;
        tracing::trace!(
            event_name = "outbox.list",
            count = operations.len(),
            "Salidas del caso enumeradas"
        );
        Ok(operations)
    }
    pub(crate) fn contains_case(&self, id: &str) -> Result<bool, VaultError> {
        self.connection
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM cases WHERE receipt_id=?1)",
                [id],
                |r| r.get(0),
            )
            .map_err(|e| read_failed("contains_case", &e))
    }
    pub fn delete_case(&mut self, id: &str, confirmed: bool) -> Result<(), VaultError> {
        if !confirmed {
            tracing::warn!(
                event_name = "case.delete_refused",
                confirmed,
                error_code = VaultError::Write.code(),
                "Borrado de caso sin confirmación: no se ha borrado nada"
            );
            return Err(VaultError::Write);
        }
        let rows = self
            .connection
            .execute("DELETE FROM cases WHERE receipt_id=?1", [id])
            .map_err(|e| write_failed("delete_case", &e))?;
        if rows == 0 {
            // Nada que borrar: no se anuncia un borrado que no ha ocurrido.
            tracing::warn!(
                event_name = "case.not_found",
                mode = self.mode.name(),
                step = "delete",
                "El caso que se pidió borrar no está en el almacén"
            );
        } else {
            tracing::info!(
                event_name = "case.delete",
                mode = self.mode.name(),
                confirmed,
                rows,
                "Caso borrado del almacén"
            );
        }
        Ok(())
    }
    fn connect(path: &Path, mode: Mode, phrase: &str, file: File) -> Result<Self, VaultError> {
        let connection = Connection::open_with_flags(
            path,
            OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )
        .map_err(|e| {
            tracing::error!(
                event_name = "vault.engine",
                step = "open",
                error_code = VaultError::Open.code(),
                error_type = sql_code(&e).as_str(),
                "El motor no pudo abrir el archivo del almacén"
            );
            VaultError::Open
        })?;
        if !apply_key(&connection, phrase) {
            return Err(engine_failed("key", None));
        }
        let cipher_version: String = connection
            .pragma_query_value(None, "cipher_version", |r| r.get(0))
            .map_err(|e| engine_failed("cipher_version", Some(&e)))?;
        if cipher_version.is_empty() {
            return Err(engine_failed("cipher_version", None));
        }
        // Primera lectura cifrada: falla igual con una frase incorrecta que con un
        // archivo dañado o ajeno; SQLCipher no permite distinguirlos.
        connection
            .query_row("SELECT count(*) FROM sqlite_master", [], |r| {
                r.get::<_, u32>(0)
            })
            .map_err(|e| key_rejected(mode, sql_code(&e).as_str()))?;
        connection.execute_batch("PRAGMA foreign_keys=ON; PRAGMA temp_store=MEMORY; PRAGMA journal_mode=DELETE; PRAGMA synchronous=FULL; PRAGMA secure_delete=ON; PRAGMA cipher_memory_security=ON;").map_err(|e| engine_failed("pragmas", Some(&e)))?;
        Ok(Self {
            connection,
            _lock: file,
            mode,
            cipher_version,
            open: false,
        })
    }
    pub fn mode(&self) -> Mode {
        self.mode
    }
    /// Solo para pruebas de otros módulos que dañan el estado guardado.
    #[cfg(test)]
    pub(crate) fn test_connection(&self) -> &Connection {
        &self.connection
    }
    pub fn cipher_version(&self) -> &str {
        &self.cipher_version
    }
    pub fn lock(self) {
        drop(self);
    }
}
fn lock_contention(
    reason: &'static str,
    error: VaultError,
    evidence: Option<String>,
) -> VaultError {
    tracing::warn!(
        event_name = "vault.lock_contention",
        reason,
        error_code = error.code(),
        error_type = evidence.as_deref(),
        "No se pudo tomar el bloqueo de sesión del almacén"
    );
    error
}
pub(crate) fn lock_file(path: &Path) -> Result<File, VaultError> {
    let path = path.with_added_extension("lock");
    if let Ok(metadata) = std::fs::symlink_metadata(&path)
        && !metadata.file_type().is_file()
    {
        return Err(lock_contention("not_regular", VaultError::Open, None));
    }
    let mut options = OpenOptions::new();
    options.read(true).write(true).create(true).truncate(false);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let file = options
        .open(&path)
        .map_err(|e| lock_contention("open", VaultError::Open, Some(format!("{:?}", e.kind()))))?;
    #[cfg(windows)]
    crate::privacy::restrict(&path).map_err(|_| VaultError::Open)?;
    file.try_lock().map_err(|e| match e {
        std::fs::TryLockError::WouldBlock => {
            lock_contention("held", VaultError::Locked, Some("WouldBlock".into()))
        }
        std::fs::TryLockError::Error(e) => {
            lock_contention("lock", VaultError::Locked, Some(format!("{:?}", e.kind())))
        }
    })?;
    // No borrar el archivo de bloqueo: otra sesión podría conservar su inode abierto.
    Ok(file)
}
pub(crate) fn validate_phrase(phrase: &str) -> Result<(), VaultError> {
    if phrase.chars().count() < 15 || phrase.len() > 512 {
        return Err(VaultError::Phrase);
    }
    Ok(())
}
fn parent_insecure(reason: &'static str, kind: Option<std::io::ErrorKind>) -> VaultError {
    tracing::warn!(
        event_name = "vault.parent_insecure",
        reason,
        error_code = VaultError::Open.code(),
        error_type = kind.map(tracing::field::debug),
        "La carpeta del almacén no es privada o no es accesible"
    );
    VaultError::Open
}
fn private_parent(path: &Path) -> Result<(), VaultError> {
    let parent = path
        .parent()
        .ok_or_else(|| parent_insecure("no_parent", None))?;
    let metadata =
        std::fs::metadata(parent).map_err(|e| parent_insecure("metadata", Some(e.kind())))?;
    if !metadata.is_dir() {
        return Err(parent_insecure("not_directory", None));
    }
    #[cfg(windows)]
    crate::privacy::restrict(parent).map_err(|_| VaultError::Open)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if metadata.permissions().mode() & 0o077 != 0 {
            return Err(parent_insecure("permissions", None));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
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
    fn phrase() -> Zeroizing<String> {
        Zeroizing::new("frase sintética exclusiva de las pruebas".into())
    }
    #[test]
    fn v21_real_cipher_reopen_wrong_phrase_and_no_overwrite() {
        let _serial = TEST_LOCK.lock().unwrap();
        let temp = private_temp();
        let path = temp.path().join("source.db");
        let mut vault = Vault::create(&path, Mode::Source, phrase(), phrase()).unwrap();
        assert!(vault.cipher_version().starts_with('4'));
        vault.connection.execute_batch("CREATE TABLE synthetic (text TEXT NOT NULL); INSERT INTO synthetic VALUES ('MARCADOR_PRIVADO_SQLCIPHER');").unwrap();
        assert!(matches!(
            Vault::unlock(&path, Mode::Source, phrase()),
            Err(VaultError::Locked)
        ));
        vault.lock();
        let before = std::fs::read(&path).unwrap();
        assert!(
            !before
                .windows(b"MARCADOR_PRIVADO_SQLCIPHER".len())
                .any(|w| w == b"MARCADOR_PRIVADO_SQLCIPHER")
        );
        assert!(!before.starts_with(b"SQLite format 3"));
        assert!(matches!(
            Vault::unlock(
                &path,
                Mode::Source,
                Zeroizing::new("otra frase sintética incorrecta".into())
            ),
            Err(VaultError::Open)
        ));
        assert!(matches!(
            Vault::create(&path, Mode::Source, phrase(), phrase()),
            Err(VaultError::Exists)
        ));
        assert_eq!(std::fs::read(&path).unwrap(), before);
        vault = Vault::unlock(&path, Mode::Source, phrase()).unwrap();
        let marker: String = vault
            .connection
            .query_row("SELECT text FROM synthetic", [], |r| r.get(0))
            .unwrap();
        assert_eq!(marker, "MARCADOR_PRIVADO_SQLCIPHER");
        assert_eq!(
            vault
                .connection
                .pragma_query_value(None, "temp_store", |r| r.get::<_, u32>(0))
                .unwrap(),
            2
        );
        let sqlite = if cfg!(target_os = "macos") {
            "/usr/bin/sqlite3"
        } else {
            "sqlite3"
        };
        if let Ok(result) = std::process::Command::new(sqlite)
            .arg(&path)
            .arg("SELECT * FROM synthetic;")
            .output()
        {
            assert!(!result.status.success());
        } else {
            eprintln!("SQLite ordinario no disponible: comprobación externa pendiente");
        }
    }
    #[test]
    fn v27_independent_modes_and_transaction_rollback() {
        let _serial = TEST_LOCK.lock().unwrap();
        let temp = private_temp();
        let source = temp.path().join("source.db");
        let viewer = temp.path().join("viewer.db");
        let vault = Vault::create(&source, Mode::Source, phrase(), phrase()).unwrap();
        vault.lock();
        assert!(matches!(
            Vault::unlock(&source, Mode::Viewer, phrase()),
            Err(VaultError::Mode)
        ));
        let mut vault = Vault::create(&viewer, Mode::Viewer, phrase(), phrase()).unwrap();
        let tx = vault.connection.transaction().unwrap();
        tx.execute_batch("CREATE TABLE rollback_test (id INTEGER PRIMARY KEY); INSERT INTO rollback_test VALUES(1);").unwrap();
        assert!(
            tx.execute("INSERT INTO rollback_test VALUES(1)", [])
                .is_err()
        );
        drop(tx);
        assert!(
            vault
                .connection
                .prepare("SELECT * FROM rollback_test")
                .is_err()
        );
        assert_eq!(vault.mode(), Mode::Viewer);
    }
    #[test]
    fn v21_phrase_policy_missing_file_and_symlinks() {
        let _serial = TEST_LOCK.lock().unwrap();
        let temp = private_temp();
        let path = temp.path().join("absent.db");
        assert!(matches!(
            Vault::unlock(&path, Mode::Source, phrase()),
            Err(VaultError::Open)
        ));
        assert!(!path.exists());
        assert!(matches!(
            Vault::create(
                &path,
                Mode::Source,
                Zeroizing::new("corta".into()),
                phrase()
            ),
            Err(VaultError::Phrase)
        ));
        assert!(!path.exists());
        assert!(matches!(
            Vault::create(
                &path,
                Mode::Source,
                phrase(),
                Zeroizing::new("confirmación diferente".into())
            ),
            Err(VaultError::Phrase)
        ));
        #[cfg(unix)]
        {
            let actual = temp.path().join("actual.db");
            std::fs::write(&actual, b"no modificar").unwrap();
            std::os::unix::fs::symlink(&actual, &path).unwrap();
            assert!(matches!(
                Vault::unlock(&path, Mode::Source, phrase()),
                Err(VaultError::Open)
            ));
            assert_eq!(std::fs::read(actual).unwrap(), b"no modificar");
        }
    }

    #[test]
    fn v03_v05_v19_v26_v27_two_vaults_reopen_and_continue_same_receipt() {
        let _serial = TEST_LOCK.lock().unwrap();
        use crate::{Comparison, FrozenLine, ImportResult, VisibleLine, verify_initial};
        let temp = private_temp();
        let source_path = temp.path().join("source.db");
        let viewer_path = temp.path().join("viewer.db");
        let mut source_vault =
            Vault::create(&source_path, Mode::Source, phrase(), phrase()).unwrap();
        let mut viewer_vault =
            Vault::create(&viewer_path, Mode::Viewer, phrase(), phrase()).unwrap();
        let mut source = SourceCase::new(
            vec![
                FrozenLine {
                    alias: "A".into(),
                    text: "PRIVADO_PERSISTENCIA".into(),
                },
                FrozenLine {
                    alias: "A".into(),
                    text: "Contexto ficticio".into(),
                },
                FrozenLine {
                    alias: "B".into(),
                    text: "Mensaje ficticio".into(),
                },
            ],
            "DESTINO_PRIVADO".into(),
        )
        .unwrap();
        let initial = source
            .decide(source.preview_initial(&[3]).unwrap(), true, false)
            .unwrap()
            .unwrap();
        source_vault.save_source(&source).unwrap();
        let mut viewer = ViewerCase::open(verify_initial(&initial).unwrap()).unwrap();
        viewer_vault.save_viewer(&viewer).unwrap();
        let id = viewer.receipt_id().to_owned();
        viewer.compare_receipt(&id).unwrap();
        viewer_vault.save_viewer(&viewer).unwrap();
        let request = viewer.make_request(2).unwrap();
        viewer_vault.save_viewer(&viewer).unwrap();
        assert!(matches!(
            source_vault.save_viewer(&viewer),
            Err(VaultError::Mode)
        ));
        assert!(matches!(
            viewer_vault.save_source(&source),
            Err(VaultError::Mode)
        ));
        drop(viewer);
        drop(source);
        source_vault.lock();
        viewer_vault.lock();
        let mut source_vault = Vault::unlock(&source_path, Mode::Source, phrase()).unwrap();
        let mut viewer_vault = Vault::unlock(&viewer_path, Mode::Viewer, phrase()).unwrap();
        let mut source = source_vault.load_source(&id).unwrap();
        let mut viewer = viewer_vault.load_viewer(&id).unwrap();
        assert_eq!(viewer.comparison(), Comparison::Matched);
        assert_eq!(source.retry_export(None).unwrap(), initial);
        assert_eq!(viewer.make_request(2).unwrap(), request);
        let grant = source
            .decide(source.preview_request(&request).unwrap(), true, false)
            .unwrap()
            .unwrap();
        source_vault.save_source(&source).unwrap();
        assert_eq!(viewer.incorporate(&grant), Ok(ImportResult::Applied));
        viewer_vault.save_viewer(&viewer).unwrap();
        drop(viewer);
        drop(source);
        source_vault.lock();
        viewer_vault.lock();
        let mut source_vault = Vault::unlock(&source_path, Mode::Source, phrase()).unwrap();
        let viewer_vault = Vault::unlock(&viewer_path, Mode::Viewer, phrase()).unwrap();
        let mut viewer = viewer_vault.load_viewer(&id).unwrap();
        assert_eq!(viewer.incorporate(&grant), Ok(ImportResult::AlreadyApplied));
        assert!(matches!(
            viewer.visible_lines()[0],
            VisibleLine::Private { position: 1 }
        ));
        assert!(
            matches!(&viewer.visible_lines()[1],VisibleLine::Revealed {position:2,text,..} if text=="Contexto ficticio")
        );
        assert_eq!(viewer.receipt_id(), id);
        source_vault.delete_case(&id, true).unwrap();
        assert!(source_vault.load_source(&id).is_err());
        assert_eq!(viewer_vault.load_viewer(&id).unwrap().receipt_id(), id);
        for path in [&source_path, &viewer_path] {
            let bytes = std::fs::read(path).unwrap();
            for marker in [
                "PRIVADO_PERSISTENCIA",
                "DESTINO_PRIVADO",
                "Contexto ficticio",
            ] {
                assert!(!bytes.windows(marker.len()).any(|w| w == marker.as_bytes()));
            }
        }
    }

    #[test]
    fn v19_v21_stale_writes_migration_rollback_and_invalid_state() {
        let _serial = TEST_LOCK.lock().unwrap();
        use crate::{FrozenLine, verify_initial};
        let temp = private_temp();
        let path = temp.path().join("viewer.db");
        let mut vault = Vault::create(&path, Mode::Viewer, phrase(), phrase()).unwrap();
        let mut source = SourceCase::new(
            vec![
                FrozenLine {
                    alias: "A".into(),
                    text: "Uno ficticio".into(),
                },
                FrozenLine {
                    alias: "B".into(),
                    text: "Dos ficticio".into(),
                },
            ],
            "Prueba".into(),
        )
        .unwrap();
        let initial = source
            .decide(source.preview_initial(&[2]).unwrap(), true, false)
            .unwrap()
            .unwrap();
        let viewer = ViewerCase::open(verify_initial(&initial).unwrap()).unwrap();
        vault.save_viewer(&viewer).unwrap();
        let id = viewer.receipt_id();
        let mut first = vault.load_viewer(id).unwrap();
        let mut stale = vault.load_viewer(id).unwrap();
        first.make_request(1).unwrap();
        vault.save_viewer(&first).unwrap();
        stale.compare_receipt(id).unwrap();
        assert!(matches!(vault.save_viewer(&stale), Err(VaultError::Write)));
        assert_eq!(
            vault.load_viewer(id).unwrap().comparison(),
            crate::Comparison::Pending
        );
        vault.connection.execute_batch("CREATE TRIGGER synthetic_write_failure BEFORE UPDATE ON cases BEGIN SELECT RAISE(FAIL,'synthetic'); END;").unwrap();
        first.compare_receipt(id).unwrap();
        assert!(matches!(vault.save_viewer(&first), Err(VaultError::Write)));
        assert_eq!(
            vault.load_viewer(id).unwrap().comparison(),
            crate::Comparison::Pending
        );
        vault
            .connection
            .execute_batch("DROP TRIGGER synthetic_write_failure;")
            .unwrap();
        vault
            .connection
            .execute_batch("DROP TABLE outbox; PRAGMA user_version=2;")
            .unwrap();
        vault.migrate().unwrap();
        assert_eq!(
            vault.load_viewer(id).unwrap().comparison(),
            crate::Comparison::Pending
        );
        vault
            .connection
            .execute("UPDATE cases SET state=x'00' WHERE receipt_id=?1", [id])
            .unwrap();
        assert!(matches!(vault.load_viewer(id), Err(VaultError::Open)));
        vault
            .connection
            .execute_batch("PRAGMA user_version=1;")
            .unwrap();
        assert!(matches!(vault.migrate(), Err(VaultError::Write)));
        assert_eq!(
            vault
                .connection
                .pragma_query_value(None, "user_version", |r| r.get::<_, u32>(0))
                .unwrap(),
            1
        );
        vault
            .connection
            .execute_batch("DROP TABLE outbox; DROP TABLE cases; PRAGMA user_version=1;")
            .unwrap();
        vault.lock();
        let vault = Vault::unlock(&path, Mode::Viewer, phrase()).unwrap();
        assert!(vault.list_cases(0).unwrap().is_empty());
        assert_eq!(
            vault
                .connection
                .pragma_query_value(None, "user_version", |r| r.get::<_, u32>(0))
                .unwrap(),
            3
        );
    }

    #[test]
    fn v19_v21_process_cut_encrypted_journal_and_full_database() {
        use std::{
            process::Command,
            time::{Duration, Instant},
        };
        const MARKER: &str = "MARCADOR_FICTICIO_DE_CORTE_7842";
        if let Ok(directory) = std::env::var("SEALEDLINES_CRASH_TEST") {
            let directory = Path::new(&directory);
            let mut vault =
                Vault::unlock(&directory.join("cut.db"), Mode::Source, phrase()).unwrap();
            vault
                .connection
                .execute_batch("PRAGMA cache_size=2")
                .unwrap();
            let tx = vault.connection.transaction().unwrap();
            tx.execute("INSERT INTO crash_probe VALUES(?1)", [MARKER.repeat(40000)])
                .unwrap();
            if std::env::var("SEALEDLINES_CRASH_PHASE").unwrap() == "after" {
                tx.commit().unwrap();
            } else {
                // Mantener la transacción viva hasta que el padre termine este proceso.
                std::mem::forget(tx);
            }
            std::fs::write(directory.join("ready"), b"ready").unwrap();
            loop {
                std::thread::park();
            }
        }
        let _serial = TEST_LOCK.lock().unwrap();
        let temp = private_temp();
        let path = temp.path().join("cut.db");
        let vault = Vault::create(&path, Mode::Source, phrase(), phrase()).unwrap();
        vault
            .connection
            .execute_batch("CREATE TABLE crash_probe(value BLOB NOT NULL)")
            .unwrap();
        vault.lock();
        for (phase, expected) in [("before", 0i64), ("after", 1)] {
            let mut child = Command::new(std::env::current_exe().unwrap())
                .args([
                    "--exact",
                    "vault::tests::v19_v21_process_cut_encrypted_journal_and_full_database",
                    "--nocapture",
                ])
                .env("SEALEDLINES_CRASH_TEST", temp.path())
                .env("SEALEDLINES_CRASH_PHASE", phase)
                .spawn()
                .unwrap();
            let deadline = Instant::now() + Duration::from_secs(30);
            while !temp.path().join("ready").exists() {
                if child.try_wait().unwrap().is_some() || Instant::now() > deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    panic!("El proceso de ensayo no llegó al punto de corte");
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            let mut found_journal = false;
            for entry in std::fs::read_dir(temp.path()).unwrap() {
                let entry = entry.unwrap();
                let bytes = std::fs::read(entry.path()).unwrap();
                assert!(
                    !bytes
                        .windows(MARKER.len())
                        .any(|part| part == MARKER.as_bytes())
                );
                found_journal |= entry.file_name().to_string_lossy().ends_with("-journal");
            }
            if phase == "before" {
                assert!(found_journal);
            }
            child.kill().unwrap();
            child.wait().unwrap();
            std::fs::remove_file(temp.path().join("ready")).unwrap();
            let vault = Vault::unlock(&path, Mode::Source, phrase()).unwrap();
            assert_eq!(
                vault
                    .connection
                    .query_row("SELECT count(*) FROM crash_probe", [], |row| row
                        .get::<_, i64>(0))
                    .unwrap(),
                expected
            );
            assert_eq!(
                vault
                    .connection
                    .query_row("PRAGMA integrity_check", [], |row| row.get::<_, String>(0))
                    .unwrap(),
                "ok"
            );
            vault.lock();
        }
        let mut vault = Vault::unlock(&path, Mode::Source, phrase()).unwrap();
        let pages: u32 = vault
            .connection
            .query_row("PRAGMA page_count", [], |row| row.get(0))
            .unwrap();
        vault
            .connection
            .execute_batch(&format!("PRAGMA max_page_count={pages}"))
            .unwrap();
        let tx = vault.connection.transaction().unwrap();
        let error = tx
            .execute("INSERT INTO crash_probe VALUES(zeroblob(4194304))", [])
            .unwrap_err();
        assert!(
            matches!(error, rusqlite::Error::SqliteFailure(code, _) if code.code == rusqlite::ErrorCode::DiskFull)
        );
        drop(tx);
        vault.lock();
        let vault = Vault::unlock(&path, Mode::Source, phrase()).unwrap();
        assert_eq!(
            vault
                .connection
                .query_row("SELECT count(*) FROM crash_probe", [], |row| row
                    .get::<_, i64>(0))
                .unwrap(),
            1
        );
    }

    #[test]
    fn v05_process_restart() {
        let _serial = TEST_LOCK.lock().unwrap();
        use crate::{FrozenLine, ImportResult, VisibleLine, verify_initial};
        if let Some(directory) = std::env::var_os("SEALEDLINES_TEST_RESTART_DIR") {
            let directory = std::path::PathBuf::from(directory);
            let mut source_vault =
                Vault::unlock(&directory.join("source.db"), Mode::Source, phrase()).unwrap();
            let mut viewer_vault =
                Vault::unlock(&directory.join("viewer.db"), Mode::Viewer, phrase()).unwrap();
            let id = viewer_vault.list_cases(0).unwrap().remove(0);
            let mut source = source_vault.load_source(&id).unwrap();
            let mut viewer = viewer_vault.load_viewer(&id).unwrap();
            let request = viewer.make_request(2).unwrap();
            let grant = source
                .decide(source.preview_request(&request).unwrap(), true, false)
                .unwrap()
                .unwrap();
            source_vault.save_source(&source).unwrap();
            assert_eq!(viewer.incorporate(&grant), Ok(ImportResult::Applied));
            viewer_vault.save_viewer(&viewer).unwrap();
            return;
        }
        let temp = private_temp();
        let mut source_vault = Vault::create(
            &temp.path().join("source.db"),
            Mode::Source,
            phrase(),
            phrase(),
        )
        .unwrap();
        let mut viewer_vault = Vault::create(
            &temp.path().join("viewer.db"),
            Mode::Viewer,
            phrase(),
            phrase(),
        )
        .unwrap();
        let session = crate::transcript::ImportSession::parse(include_bytes!(
            "../../../examples/whatsapp/android.txt"
        ))
        .unwrap();
        let mut session = session;
        let review = session.review_range(2, 4).unwrap();
        let rows: Vec<FrozenLine> = session.accept(review, true, true, true).unwrap();
        let mut source = SourceCase::new(rows, "Destinatario ficticio".into()).unwrap();
        let initial = source
            .decide(source.preview_initial(&[3]).unwrap(), true, false)
            .unwrap()
            .unwrap();
        source_vault.save_source(&source).unwrap();
        let mut viewer = ViewerCase::open(verify_initial(&initial).unwrap()).unwrap();
        let id = viewer.receipt_id().to_owned();
        viewer_vault.save_viewer(&viewer).unwrap();
        viewer.make_request(2).unwrap();
        viewer_vault.save_viewer(&viewer).unwrap();
        drop(viewer);
        drop(source);
        source_vault.lock();
        viewer_vault.lock();
        let result = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "vault::tests::v05_process_restart",
                "--nocapture",
            ])
            .env("SEALEDLINES_TEST_RESTART_DIR", temp.path())
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "El proceso de ensayo debe completar la ampliación"
        );
        let viewer_vault =
            Vault::unlock(&temp.path().join("viewer.db"), Mode::Viewer, phrase()).unwrap();
        let viewer = viewer_vault.load_viewer(&id).unwrap();
        assert_eq!(viewer.receipt_id(), id);
        assert!(matches!(
            viewer.visible_lines()[0],
            VisibleLine::Private { position: 1 }
        ));
        assert!(
            matches!(&viewer.visible_lines()[1],VisibleLine::Revealed {position:2,text,..} if text=="Voy a denunciar el vertido.")
        );
    }
    // --- Registro de diagnóstico ---

    use sealedlines_diagnostics::testing::{capture as capture_all, named};
    use serde_json::Value;

    /// Solo los eventos de este nivel (almacén, servicio y carpetas): otros
    /// módulos del núcleo emiten los suyos y tienen sus propias pruebas.
    fn capture<T>(run: impl FnOnce() -> T) -> (T, Vec<Value>) {
        let (result, mut events) = capture_all(run);
        events.retain(|e| matches!(e["component"].as_str(), Some("vault" | "app" | "privacy")));
        (result, events)
    }

    /// Todo evento lleva nombre y ninguno perdió un campo por no ser admitido.
    fn assert_clean(events: &[Value]) {
        assert!(!events.is_empty());
        for event in events {
            assert!(
                event["event_name"].is_string(),
                "evento sin nombre: {event}"
            );
            assert!(!event.to_string().contains("[redacted]"), "{event}");
        }
    }
    fn at_level(events: &[Value], level: &str) -> usize {
        events.iter().filter(|e| e["level"] == level).count()
    }
    fn synthetic_viewer() -> ViewerCase {
        use crate::{FrozenLine, verify_initial};
        let mut source = SourceCase::new(
            vec![
                FrozenLine {
                    alias: "A".into(),
                    text: "Uno ficticio".into(),
                },
                FrozenLine {
                    alias: "B".into(),
                    text: "Dos ficticio".into(),
                },
            ],
            "Prueba".into(),
        )
        .unwrap();
        let initial = source
            .decide(source.preview_initial(&[2]).unwrap(), true, false)
            .unwrap()
            .unwrap();
        ViewerCase::open(verify_initial(&initial).unwrap()).unwrap()
    }

    #[test]
    fn log_create_open_and_close_carry_mode_and_duration() {
        let _serial = TEST_LOCK.lock().unwrap();
        let temp = private_temp();
        let path = temp.path().join("source.db");
        let ((), events) = capture(|| {
            Vault::create(&path, Mode::Source, phrase(), phrase())
                .unwrap()
                .lock();
            Vault::unlock(&path, Mode::Source, phrase()).unwrap().lock();
        });
        assert_clean(&events);
        assert_eq!(at_level(&events, "WARN") + at_level(&events, "ERROR"), 0);
        let created = named(&events, "vault.create");
        assert_eq!(created.len(), 1);
        assert_eq!(created[0]["level"], "INFO");
        assert_eq!(created[0]["mode"], "source");
        assert_eq!(created[0]["schema_to"], 3);
        assert!(created[0]["duration_ms"].is_u64());
        // Un almacén nuevo se construye desde el esquema 1.
        let migrated = named(&events, "vault.migrate");
        assert_eq!(migrated.len(), 1);
        assert_eq!(migrated[0]["schema_from"], 1);
        let opened = named(&events, "vault.open");
        assert_eq!(opened.len(), 1);
        assert_eq!(opened[0]["level"], "INFO");
        assert_eq!(opened[0]["mode"], "source");
        assert_eq!(opened[0]["version"], 3);
        assert!(opened[0]["duration_ms"].is_u64());
        let closed = named(&events, "vault.close");
        assert_eq!(closed.len(), 2, "un cierre por almacén, sin duplicar");
        for event in closed {
            assert_eq!(event["level"], "INFO");
            assert_eq!(event["mode"], "source");
            let mut keys: Vec<&str> = event
                .as_object()
                .unwrap()
                .keys()
                .map(String::as_str)
                .collect();
            keys.sort_unstable();
            assert_eq!(
                keys,
                [
                    "component",
                    "environment",
                    "event_name",
                    "level",
                    "message",
                    "mode",
                    "service",
                    "timestamp"
                ]
            );
        }
        let order: Vec<&str> = events
            .iter()
            .filter_map(|e| e["event_name"].as_str())
            .filter(|name| matches!(*name, "vault.create" | "vault.open" | "vault.close"))
            .collect();
        assert_eq!(
            order,
            ["vault.create", "vault.close", "vault.open", "vault.close"]
        );
    }

    #[test]
    fn log_wrong_phrase_is_a_warning_and_never_an_error() {
        let _serial = TEST_LOCK.lock().unwrap();
        let temp = private_temp();
        let path = temp.path().join("source.db");
        Vault::create(&path, Mode::Source, phrase(), phrase())
            .unwrap()
            .lock();
        let (result, events) = capture(|| {
            Vault::unlock(
                &path,
                Mode::Source,
                Zeroizing::new("otra frase sintética incorrecta".into()),
            )
            .map(|_| ())
        });
        assert_eq!(result, Err(VaultError::Open));
        assert_clean(&events);
        let rejected = named(&events, "vault.key_rejected");
        assert_eq!(rejected.len(), 1);
        assert_eq!(rejected[0]["level"], "WARN");
        assert_eq!(rejected[0]["mode"], "source");
        assert_eq!(rejected[0]["error_code"], "VAULT_OPEN");
        assert_eq!(rejected[0]["error_type"], "NotADatabase");
        assert_eq!(events.len(), 1, "un único evento por el fallo: {events:?}");
        assert_eq!(at_level(&events, "ERROR"), 0);
        assert!(named(&events, "vault.open").is_empty());
        // Un almacén que no llegó a abrirse no anuncia su cierre.
        assert!(named(&events, "vault.close").is_empty());
    }

    #[test]
    fn log_rejections_lock_contention_mode_and_insecure_parent() {
        let _serial = TEST_LOCK.lock().unwrap();
        let temp = private_temp();
        let path = temp.path().join("source.db");
        let mut vault = Vault::create(&path, Mode::Source, phrase(), phrase()).unwrap();
        let (result, events) = capture(|| Vault::unlock(&path, Mode::Source, phrase()).map(|_| ()));
        assert_eq!(result, Err(VaultError::Locked));
        assert_clean(&events);
        assert_eq!(events.len(), 1);
        let contention = named(&events, "vault.lock_contention");
        assert_eq!(contention[0]["level"], "WARN");
        assert_eq!(contention[0]["reason"], "held");
        assert_eq!(contention[0]["error_code"], "VAULT_LOCKED");
        assert_eq!(contention[0]["error_type"], "WouldBlock");

        let ((), events) = capture(|| {
            assert_eq!(vault.require(Mode::Viewer), Err(VaultError::Mode));
            assert_eq!(vault.delete_case("ausente", false), Err(VaultError::Write));
            assert!(vault.load_source("ausente").is_err());
            vault.delete_case("ausente", true).unwrap();
            assert!(vault.list_cases(0).unwrap().is_empty());
        });
        assert_clean(&events);
        assert_eq!(at_level(&events, "ERROR"), 0);
        let mismatch = named(&events, "vault.mode_mismatch");
        assert_eq!(mismatch[0]["level"], "WARN");
        assert_eq!(mismatch[0]["mode"], "source");
        assert_eq!(named(&events, "case.delete_refused")[0]["confirmed"], false);
        // Cargar y borrar un caso ausente: dos avisos y ningún borrado anunciado.
        let absent = named(&events, "case.not_found");
        assert_eq!(absent.len(), 2);
        assert_eq!(absent[0]["level"], "WARN");
        assert_eq!(absent[1]["level"], "WARN");
        assert_eq!(absent[1]["step"], "delete");
        assert!(named(&events, "case.delete").is_empty());
        assert_eq!(at_level(&events, "INFO"), 0);
        let listed = named(&events, "case.list");
        assert_eq!(listed[0]["level"], "TRACE");
        assert_eq!(listed[0]["count"], 0);
        vault.lock();

        let (result, events) = capture(|| {
            let short = Vault::create(
                &temp.path().join("otra.db"),
                Mode::Source,
                Zeroizing::new("corta".into()),
                phrase(),
            )
            .map(|_| ());
            assert_eq!(short, Err(VaultError::Phrase));
            assert_eq!(
                Vault::create(&path, Mode::Source, phrase(), phrase()).map(|_| ()),
                Err(VaultError::Exists)
            );
            assert_eq!(
                Vault::unlock(&temp.path().join("ausente.db"), Mode::Source, phrase()).map(|_| ()),
                Err(VaultError::Open)
            );
            Vault::unlock(&path, Mode::Viewer, phrase()).map(|_| ())
        });
        assert_eq!(result, Err(VaultError::Mode));
        assert_clean(&events);
        assert_eq!(events.len(), 4, "{events:?}");
        assert_eq!(at_level(&events, "WARN"), 4);
        let refused = named(&events, "vault.create_rejected");
        assert_eq!(refused[0]["error_code"], "VAULT_PHRASE");
        assert!(refused[0].get("error_type").is_none());
        assert_eq!(refused[1]["error_code"], "VAULT_EXISTS");
        assert_eq!(refused[1]["error_type"], "AlreadyExists");
        let rejected = named(&events, "vault.open_rejected");
        assert_eq!(rejected[0]["reason"], "metadata");
        assert_eq!(rejected[0]["error_type"], "NotFound");
        assert_eq!(rejected[1]["reason"], "mode");
        assert_eq!(rejected[1]["error_code"], "VAULT_MODE");
        assert_eq!(rejected[1]["mode"], "viewer");

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(temp.path(), std::fs::Permissions::from_mode(0o755)).unwrap();
            let (result, events) =
                capture(|| Vault::unlock(&path, Mode::Source, phrase()).map(|_| ()));
            assert_eq!(result, Err(VaultError::Open));
            assert_clean(&events);
            assert_eq!(events.len(), 1);
            let insecure = named(&events, "vault.parent_insecure");
            assert_eq!(insecure[0]["level"], "WARN");
            assert_eq!(insecure[0]["reason"], "permissions");
        }
    }

    #[test]
    fn log_migration_reports_schema_versions() {
        let _serial = TEST_LOCK.lock().unwrap();
        let temp = private_temp();
        let path = temp.path().join("viewer.db");
        let vault = Vault::create(&path, Mode::Viewer, phrase(), phrase()).unwrap();
        vault
            .connection
            .execute_batch("DROP TABLE outbox; PRAGMA user_version=2;")
            .unwrap();
        vault.lock();
        let (mut vault, events) = capture(|| Vault::unlock(&path, Mode::Viewer, phrase()).unwrap());
        assert_clean(&events);
        let migrated = named(&events, "vault.migrate");
        assert_eq!(migrated.len(), 1);
        assert_eq!(migrated[0]["level"], "INFO");
        assert_eq!(migrated[0]["schema_from"], 2);
        assert_eq!(migrated[0]["schema_to"], 3);
        assert!(migrated[0]["duration_ms"].is_u64());
        assert_eq!(named(&events, "vault.open")[0]["version"], 2);

        // Ya al día: no hay nada que anunciar.
        let (result, events) = capture(|| vault.migrate());
        assert_eq!(result, Ok(()));
        assert!(events.is_empty());

        // Migración imposible: la tabla ya existe y la transacción se revierte.
        vault
            .connection
            .execute_batch("PRAGMA user_version=1;")
            .unwrap();
        let (result, events) = capture(|| vault.migrate());
        assert_eq!(result, Err(VaultError::Write));
        assert_clean(&events);
        assert_eq!(events.len(), 1);
        let failed = named(&events, "vault.migrate_failed");
        assert_eq!(failed[0]["level"], "ERROR");
        assert_eq!(failed[0]["step"], "cases");
        assert_eq!(failed[0]["schema_from"], 1);
        assert_eq!(failed[0]["schema_to"], 3);
        assert_eq!(failed[0]["error_type"], "Unknown");
    }

    #[test]
    fn log_stale_write_outbox_conflict_sql_failures_and_integrity() {
        let _serial = TEST_LOCK.lock().unwrap();
        let temp = private_temp();
        let path = temp.path().join("viewer.db");
        let mut vault = Vault::create(&path, Mode::Viewer, phrase(), phrase()).unwrap();
        let viewer = synthetic_viewer();
        let id = viewer.receipt_id().to_owned();
        let id = id.as_str();
        let ((), events) = capture(|| vault.save_viewer(&viewer).unwrap());
        assert_clean(&events);
        let saved = named(&events, "vault.save");
        assert_eq!(saved[0]["level"], "DEBUG");
        assert_eq!(saved[0]["revision"], viewer.revision());
        assert!(saved[0]["bytes"].as_u64().unwrap() > 0);

        let mut first = vault.load_viewer(id).unwrap();
        let mut stale = vault.load_viewer(id).unwrap();
        first.make_request(1).unwrap();
        vault.save_viewer(&first).unwrap();
        stale.compare_receipt(id).unwrap();
        let (result, events) = capture(|| vault.save_viewer(&stale));
        assert_eq!(result, Err(VaultError::Write));
        assert_clean(&events);
        assert_eq!(events.len(), 1);
        let stale_write = named(&events, "vault.stale_write");
        assert_eq!(stale_write[0]["level"], "WARN");
        assert_eq!(stale_write[0]["revision"], stale.revision());
        assert_eq!(stale_write[0]["error_code"], "VAULT_WRITE");

        // Misma operación con otros bytes: conflicto de la salida reservada.
        let state = first.snapshot().unwrap();
        let (result, events) = capture(|| {
            vault
                .save(id, None, first.revision(), &state, Some(("op", b"uno")))
                .unwrap();
            vault.save(id, None, first.revision(), &state, Some(("op", b"dos")))
        });
        assert_eq!(result, Err(VaultError::Write));
        assert_clean(&events);
        let conflict = named(&events, "outbox.conflict");
        assert_eq!(conflict.len(), 1);
        assert_eq!(conflict[0]["level"], "ERROR");
        assert_eq!(at_level(&events, "ERROR"), 1);

        // Restricción incumplida: rechazo previsto, con el código de SQLite.
        vault.connection.execute_batch("CREATE TRIGGER synthetic_write_failure BEFORE UPDATE ON cases BEGIN SELECT RAISE(FAIL,'TEXTO_DEL_MOTOR'); END;").unwrap();
        first.compare_receipt(id).unwrap();
        let (result, events) = capture(|| vault.save_viewer(&first));
        assert_eq!(result, Err(VaultError::Write));
        assert_clean(&events);
        assert_eq!(events.len(), 1);
        let failed = named(&events, "vault.write_failed");
        assert_eq!(failed[0]["level"], "WARN");
        assert_eq!(failed[0]["step"], "write_case");
        assert_eq!(failed[0]["error_type"], "ConstraintViolation");
        assert!(!failed[0].to_string().contains("TEXTO_DEL_MOTOR"));
        vault
            .connection
            .execute_batch("DROP TRIGGER synthetic_write_failure;")
            .unwrap();

        // Disco lleno real: el código queda visible y es un error.
        let pages: u32 = vault
            .connection
            .query_row("PRAGMA page_count", [], |row| row.get(0))
            .unwrap();
        vault
            .connection
            .execute_batch(&format!(
                "CREATE TABLE probe(value BLOB NOT NULL); PRAGMA max_page_count={};",
                pages + 1
            ))
            .unwrap();
        let full = vault
            .connection
            .execute("INSERT INTO probe VALUES(zeroblob(4194304))", [])
            .unwrap_err();
        let (result, events) = capture(|| write_failed("commit", &full));
        assert_eq!(result, VaultError::Write);
        assert_clean(&events);
        assert_eq!(events[0]["level"], "ERROR");
        assert_eq!(events[0]["event_name"], "vault.write_failed");
        assert_eq!(events[0]["error_type"], "DiskFull");
        assert_eq!(events[0]["step"], "commit");

        // Integridad: revisión que no corresponde y estado ilegible.
        let (loaded, events) = capture(|| vault.load_viewer(id).map(|_| ()));
        assert_eq!(loaded, Ok(()));
        assert_eq!(named(&events, "case.load")[0]["level"], "DEBUG");
        assert_eq!(named(&events, "case.load")[0]["mode"], "viewer");
        vault
            .connection
            .execute(
                "UPDATE cases SET revision=revision+5 WHERE receipt_id=?1",
                [id],
            )
            .unwrap();
        let (result, events) = capture(|| vault.load_viewer(id).map(|_| ()));
        assert_eq!(result, Err(VaultError::Open));
        assert_clean(&events);
        assert_eq!(events.len(), 1);
        assert_eq!(events[0]["event_name"], "vault.integrity_failure");
        assert_eq!(events[0]["step"], "revision");
        vault
            .connection
            .execute("UPDATE cases SET state=x'00' WHERE receipt_id=?1", [id])
            .unwrap();
        let (result, events) = capture(|| vault.load_viewer(id).map(|_| ()));
        assert_eq!(result, Err(VaultError::Open));
        assert_clean(&events);
        assert_eq!(events.len(), 1);
        let integrity = named(&events, "vault.integrity_failure");
        assert_eq!(integrity[0]["level"], "DEBUG");
        assert_eq!(integrity[0]["step"], "restore");
        assert_eq!(integrity[0]["error_code"], "PROTO_FORMAT");
        for event in &events {
            assert!(!event.to_string().contains(id));
        }
    }

    /// Solo avisos y errores, de cualquier componente.
    fn loud(events: &[Value]) -> Vec<&Value> {
        events
            .iter()
            .filter(|e| e["level"] == "WARN" || e["level"] == "ERROR")
            .collect()
    }

    #[test]
    fn log_corrupted_stored_case_is_one_error_and_no_security_warning() {
        let _serial = TEST_LOCK.lock().unwrap();
        use crate::FrozenLine;
        let temp = private_temp();
        // Lector: estado ilegible y entrega guardada con la firma alterada.
        let mut vault = Vault::create(
            &temp.path().join("viewer.db"),
            Mode::Viewer,
            phrase(),
            phrase(),
        )
        .unwrap();
        let case = synthetic_viewer();
        let id = case.receipt_id().to_owned();
        vault.save_viewer(&case).unwrap();
        let stored: Vec<u8> = vault
            .connection
            .query_row("SELECT state FROM cases", [], |r| r.get(0))
            .unwrap();
        let mut snapshot: Value = serde_json::from_slice(&stored).unwrap();
        let mut envelope: Value =
            serde_json::from_str(snapshot["initial"].as_str().unwrap()).unwrap();
        let delivery = envelope["delivery"].as_str().unwrap().to_owned();
        let cut = delivery.len() - 12;
        let flipped = if delivery.as_bytes()[cut] == b'A' {
            "B"
        } else {
            "A"
        };
        envelope["delivery"] =
            format!("{}{flipped}{}", &delivery[..cut], &delivery[cut + 1..]).into();
        snapshot["initial"] = serde_json::to_string(&envelope).unwrap().into();
        for (state, step, code) in [
            (vec![0], "snapshot_json", "PROTO_FORMAT"),
            (
                serde_json::to_vec(&snapshot).unwrap(),
                "initial_verify",
                "PROTO_SIGNATURE",
            ),
        ] {
            vault
                .connection
                .execute("UPDATE cases SET state=?1", [state])
                .unwrap();
            let (result, events) = capture_all(|| vault.load_viewer(&id).map(|_| ()));
            assert_eq!(result, Err(VaultError::Open), "{step}");
            let high = loud(&events);
            assert_eq!(high.len(), 1, "{step}: {high:?}");
            assert_eq!(high[0]["level"], "ERROR");
            assert_eq!(high[0]["event_name"], "case.restore_failed");
            assert_eq!(high[0]["step"], step);
            assert_eq!(high[0]["error_code"], code);
            let seen = named(&events, "vault.integrity_failure");
            assert_eq!(seen.len(), 1);
            assert_eq!(seen[0]["level"], "DEBUG");
            assert_eq!(seen[0]["error_code"], code);
            for rejected in named(&events, "signature.rejected") {
                assert_eq!(rejected["level"], "DEBUG");
            }
            assert!(named(&events, "case.load").is_empty());
        }
        vault.lock();

        // Fuente: la entrega inicial guardada deja de verificar.
        let mut vault = Vault::create(
            &temp.path().join("source.db"),
            Mode::Source,
            phrase(),
            phrase(),
        )
        .unwrap();
        let mut source = SourceCase::new(
            vec![FrozenLine {
                alias: "A".into(),
                text: "Uno ficticio".into(),
            }],
            "Prueba".into(),
        )
        .unwrap();
        source
            .decide(source.preview_initial(&[1]).unwrap(), true, true)
            .unwrap()
            .unwrap();
        let id = source.receipt_id().to_owned();
        vault.save_source(&source).unwrap();
        let stored: Vec<u8> = vault
            .connection
            .query_row("SELECT state FROM cases", [], |r| r.get(0))
            .unwrap();
        let mut snapshot: Value = serde_json::from_slice(&stored).unwrap();
        let initial = snapshot["initial"].as_str().unwrap().to_owned();
        let mut envelope: Value = serde_json::from_str(&initial).unwrap();
        let delivery = envelope["delivery"].as_str().unwrap().to_owned();
        let cut = delivery.len() - 12;
        let flipped = if delivery.as_bytes()[cut] == b'A' {
            "B"
        } else {
            "A"
        };
        envelope["delivery"] =
            format!("{}{flipped}{}", &delivery[..cut], &delivery[cut + 1..]).into();
        snapshot["initial"] = serde_json::to_string(&envelope).unwrap().into();
        vault
            .connection
            .execute(
                "UPDATE cases SET state=?1",
                [serde_json::to_vec(&snapshot).unwrap()],
            )
            .unwrap();
        let (result, events) = capture_all(|| vault.load_source(&id).map(|_| ()));
        assert_eq!(result, Err(VaultError::Open));
        let high = loud(&events);
        assert_eq!(high.len(), 1, "{high:?}");
        assert_eq!(high[0]["level"], "ERROR");
        assert_eq!(high[0]["event_name"], "case.restore_failed");
        assert_eq!(high[0]["component"], "source");
        let rejected = named(&events, "signature.rejected");
        assert!(!rejected.is_empty());
        assert!(rejected.iter().all(|e| e["level"] == "DEBUG"));
        // El almacén sigue siendo quien detecta lo que solo él puede ver.
        vault
            .connection
            .execute("UPDATE cases SET state=?1, revision=revision+5", [stored])
            .unwrap();
        let (result, events) = capture_all(|| vault.load_source(&id).map(|_| ()));
        assert_eq!(result, Err(VaultError::Open));
        let high = loud(&events);
        assert_eq!(high.len(), 1, "{high:?}");
        assert_eq!(high[0]["level"], "ERROR");
        assert_eq!(high[0]["event_name"], "vault.integrity_failure");
        assert_eq!(high[0]["step"], "revision");
    }

    #[test]
    fn log_stored_request_failing_its_checks_is_one_error() {
        let _serial = TEST_LOCK.lock().unwrap();
        use crate::app::{AppError, ExportResult, Output, make_request, retry_export};
        let temp = private_temp();
        let mut vault = Vault::create(
            &temp.path().join("viewer.db"),
            Mode::Viewer,
            phrase(),
            phrase(),
        )
        .unwrap();
        let case = synthetic_viewer();
        let id = case.receipt_id().to_owned();
        vault.save_viewer(&case).unwrap();
        let first = temp.path().join("request.slines");
        let ExportResult::Written { operation_id, .. } =
            make_request(&mut vault, &id, 1, Some(Output::File(&first))).unwrap()
        else {
            panic!("La petición debe quedar escrita");
        };
        let snapshot: Value = serde_json::from_slice(&case.snapshot().unwrap()).unwrap();
        let initial = snapshot["initial"].as_str().unwrap().as_bytes().to_vec();
        // Una petición válida para la misma posición, pero no la reservada.
        let mut other: Value = serde_json::from_slice(&std::fs::read(&first).unwrap()).unwrap();
        other["requestId"] = uuid::Uuid::new_v4().to_string().into();
        let other = serde_json::to_vec(&other).unwrap();
        for (bytes, step, error) in [
            (b"{}".to_vec(), "document", crate::Error::Format),
            (initial, "slot", crate::Error::Format),
            (other, "state", crate::Error::RequestMismatch),
        ] {
            vault
                .connection
                .execute("UPDATE outbox SET bytes=?1", [bytes])
                .unwrap();
            let copy = temp.path().join("copy.slines");
            let (result, events) = capture_all(|| {
                retry_export(&mut vault, &id, &operation_id, Some(Output::File(&copy)))
            });
            assert_eq!(result, Err(AppError::Protocol(error)), "{step}");
            assert!(!copy.exists());
            let high = loud(&events);
            assert_eq!(high.len(), 1, "{step}: {high:?}");
            assert_eq!(high[0]["level"], "ERROR");
            assert_eq!(high[0]["event_name"], "delivery.retry_mismatch");
            assert_eq!(high[0]["mode"], "viewer");
            assert_eq!(high[0]["step"], step);
            assert_eq!(high[0]["error_code"], error.code());
            for event in &events {
                assert!(!event.to_string().contains(&id));
                assert!(!event.to_string().contains("[redacted]"), "{event}");
            }
        }
    }

    #[test]
    fn log_delete_announces_only_a_real_deletion() {
        let _serial = TEST_LOCK.lock().unwrap();
        let temp = private_temp();
        let mut vault = Vault::create(
            &temp.path().join("viewer.db"),
            Mode::Viewer,
            phrase(),
            phrase(),
        )
        .unwrap();
        let case = synthetic_viewer();
        let id = case.receipt_id().to_owned();
        vault.save_viewer(&case).unwrap();
        let ((), events) = capture(|| vault.delete_case(&id, true).unwrap());
        assert_clean(&events);
        assert_eq!(events.len(), 1);
        assert_eq!(events[0]["event_name"], "case.delete");
        assert_eq!(events[0]["level"], "INFO");
        assert_eq!(events[0]["rows"], 1);
        assert_eq!(events[0]["confirmed"], true);
        // Repetirlo no borra nada y no lo anuncia.
        let ((), events) = capture(|| vault.delete_case(&id, true).unwrap());
        assert_clean(&events);
        assert_eq!(events.len(), 1);
        assert_eq!(events[0]["event_name"], "case.not_found");
        assert_eq!(events[0]["level"], "WARN");
        assert_eq!(events[0]["step"], "delete");
        assert!(!events[0].to_string().contains(&id));
    }

    #[test]
    fn log_export_unmarked_and_tampered_outbox() {
        let _serial = TEST_LOCK.lock().unwrap();
        use crate::FrozenLine;
        use crate::app::{ExportResult, Output, commit_initial, retry_export};
        let temp = private_temp();
        let mut vault = Vault::create(
            &temp.path().join("source.db"),
            Mode::Source,
            phrase(),
            phrase(),
        )
        .unwrap();
        let draft = SourceCase::new(
            vec![
                FrozenLine {
                    alias: "A".into(),
                    text: "Uno ficticio".into(),
                },
                FrozenLine {
                    alias: "B".into(),
                    text: "Dos ficticio".into(),
                },
            ],
            "Prueba".into(),
        )
        .unwrap();
        let preview = draft.preview_initial(&[2]).unwrap();
        // El archivo se escribe pero la anotación falla: queda pendiente.
        vault.connection.execute_batch("CREATE TRIGGER synthetic_mark_failure BEFORE UPDATE ON outbox BEGIN SELECT RAISE(FAIL,'synthetic'); END;").unwrap();
        let first = temp.path().join("initial.slines");
        let (result, events) = capture(|| {
            commit_initial(
                &mut vault,
                draft,
                preview,
                Some(Output::File(&first)),
                false,
            )
            .unwrap()
        });
        let ExportResult::Pending { receipt_id: id, .. } = result else {
            panic!("La salida debe quedar pendiente");
        };
        assert!(first.exists());
        assert_clean(&events);
        let pending = named(&events, "delivery.pending");
        assert_eq!(pending.len(), 1);
        assert_eq!(pending[0]["level"], "WARN");
        assert_eq!(pending[0]["step"], "mark_written");
        assert_eq!(pending[0]["error_code"], "VAULT_WRITE");
        let cause = named(&events, "vault.write_failed");
        assert_eq!(cause.len(), 1);
        assert_eq!(cause[0]["step"], "mark_written");
        assert_eq!(cause[0]["error_type"], "ConstraintViolation");
        assert_eq!(named(&events, "delivery.initial")[0]["result"], "pending");
        assert!(named(&events, "delivery.written").is_empty());
        vault
            .connection
            .execute_batch("DROP TRIGGER synthetic_mark_failure;")
            .unwrap();

        // La salida reservada ya no es la que el caso emitiría: defecto de integridad.
        vault
            .connection
            .execute("UPDATE outbox SET bytes=x'7b7d'", [])
            .unwrap();
        let copy = temp.path().join("copy.slines");
        let (result, events) =
            capture(|| retry_export(&mut vault, &id, "initial", Some(Output::File(&copy))));
        assert_eq!(
            result,
            Err(crate::app::AppError::Protocol(crate::Error::Profile))
        );
        assert!(!copy.exists());
        assert_clean(&events);
        let mismatch = named(&events, "delivery.retry_mismatch");
        assert_eq!(mismatch.len(), 1);
        assert_eq!(mismatch[0]["level"], "ERROR");
        assert_eq!(mismatch[0]["mode"], "source");
        assert_eq!(mismatch[0]["step"], "state");
        assert_eq!(mismatch[0]["error_code"], "PROTO_PROFILE");
        assert_eq!(at_level(&events, "ERROR"), 1);
        assert!(named(&events, "delivery.retry").is_empty());
        for event in &events {
            assert!(!event.to_string().contains(&id));
        }
    }
}
