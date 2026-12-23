//! Almacenes independientes con SQLCipher real. Nunca hay recuperación en claro.
use crate::{SourceCase, ViewerCase};
use rusqlite::{Connection, OpenFlags, OptionalExtension};
use std::{
    fs::{File, OpenOptions},
    path::Path,
    time::Instant,
};
use zeroize::Zeroizing;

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
mod test_support;
#[cfg(test)]
mod tests;
