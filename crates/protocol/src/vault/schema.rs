//! Esquema del almacén: creación, identidad y migraciones.
use super::{Failure, LOG_TARGET, Mode, Vault, VaultError, error::sql_code};
use crate::metrics::elapsed_ms;
use rusqlite::Transaction;
use std::time::Instant;

/// Versión del esquema que deja `migrate`.
pub(super) const SCHEMA_VERSION: u32 = 3;
/// Primera versión del esquema: solo la tabla de identidad.
const FIRST_SCHEMA_VERSION: u32 = 1;
/// Marca que identifica un almacén de SealedLines.
const MARKER: &str = "sealedlines-vault";

const CREATE_META: &str = "CREATE TABLE meta (id INTEGER PRIMARY KEY CHECK(id=1), marker TEXT NOT NULL, mode TEXT NOT NULL); PRAGMA user_version=1;";
const INSERT_META: &str = "INSERT INTO meta VALUES (1, ?1, ?2)";
const CREATE_CASES: &str = "CREATE TABLE cases (receipt_id TEXT PRIMARY KEY NOT NULL, label TEXT UNIQUE, revision INTEGER NOT NULL CHECK(revision>=0), state BLOB NOT NULL);";
const CREATE_OUTBOX: &str = "CREATE TABLE outbox (receipt_id TEXT NOT NULL REFERENCES cases(receipt_id) ON DELETE CASCADE, operation_id TEXT NOT NULL, bytes BLOB NOT NULL, written INTEGER NOT NULL DEFAULT 0 CHECK(written IN (0,1)), PRIMARY KEY(receipt_id,operation_id)); PRAGMA user_version=3;";

/// Un paso de la migración no se completó: consta sin cambiar nada.
fn migrate_failed(step: &'static str, from: Option<u32>, error: &rusqlite::Error) {
    tracing::error!(
        target: LOG_TARGET,
        event_name = "vault.migrate_failed",
        step,
        schema_from = from,
        schema_to = SCHEMA_VERSION,
        error_type = sql_code(error).as_str(),
        "No se pudo actualizar el esquema del almacén; no se ha cambiado nada"
    );
}

fn version_unsupported(version: u32) {
    tracing::error!(
        target: LOG_TARGET,
        event_name = "vault.migrate_failed",
        step = "version",
        schema_from = version,
        schema_to = SCHEMA_VERSION,
        "Versión de esquema no admitida"
    );
}

fn version_rejected(mode: Mode, version: u32) {
    tracing::warn!(
        target: LOG_TARGET,
        event_name = "vault.open_rejected",
        mode = mode.name(),
        reason = "version",
        version,
        error_code = VaultError::Open.code(),
        "No se ha abierto el almacén"
    );
}

impl Vault {
    /// Deja en un almacén recién creado su identidad: marca, modo y versión 1.
    pub(super) fn initialize(&mut self) -> Result<(), VaultError> {
        let transaction = self
            .connection
            .transaction()
            .map_err(|e| Failure::write("create_begin", &e).reported())?;
        transaction
            .execute_batch(CREATE_META)
            .map_err(|e| Failure::write("create_schema", &e).reported())?;
        transaction
            .execute(INSERT_META, [MARKER, self.mode.name()])
            .map_err(|e| Failure::write("create_meta", &e).reported())?;
        transaction
            .commit()
            .map_err(|e| Failure::write("create_commit", &e).reported())
    }

    /// Versión del esquema de un almacén que se abre, si esta versión la admite.
    pub(super) fn supported_version(&self) -> Result<u32, VaultError> {
        let mode = self.mode;
        let version: u32 = self
            .connection
            .pragma_query_value(None, "user_version", |r| r.get(0))
            .map_err(|e| {
                Failure::open(mode, "version", VaultError::Open, Some(sql_code(&e))).reported()
            })?;
        if !matches!(version, FIRST_SCHEMA_VERSION..=SCHEMA_VERSION) {
            version_rejected(mode, version);
            return Err(VaultError::Open);
        }
        Ok(version)
    }

    /// Comprueba que el archivo es un almacén de SealedLines y del modo pedido.
    pub(super) fn check_identity(&self) -> Result<(), VaultError> {
        let mode = self.mode;
        let (marker, stored_mode): (String, String) = self
            .connection
            .query_row("SELECT marker, mode FROM meta WHERE id=1", [], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })
            .map_err(|e| {
                Failure::open(mode, "marker", VaultError::Open, Some(sql_code(&e))).reported()
            })?;
        if marker != MARKER {
            return Err(Failure::open(mode, "marker", VaultError::Open, None).reported());
        }
        if stored_mode != mode.name() {
            return Err(Failure::open(mode, "mode", VaultError::Mode, None).reported());
        }
        Ok(())
    }

    pub(super) fn migrate(&mut self) -> Result<(), VaultError> {
        let start = Instant::now();
        let version: u32 = self
            .connection
            .pragma_query_value(None, "user_version", |r| r.get(0))
            .map_err(|e| {
                migrate_failed("version", None, &e);
                VaultError::Open
            })?;
        if version == SCHEMA_VERSION {
            return Ok(());
        }
        if !matches!(version, 1 | 2) {
            version_unsupported(version);
            return Err(VaultError::Open);
        }
        let tx = self.connection.transaction().map_err(|e| {
            migrate_failed("begin", Some(version), &e);
            VaultError::Write
        })?;
        upgrade(&tx, version)?;
        tx.commit().map_err(|e| {
            migrate_failed("commit", Some(version), &e);
            VaultError::Write
        })?;
        tracing::info!(
            target: LOG_TARGET,
            event_name = "vault.migrate",
            schema_from = version,
            schema_to = SCHEMA_VERSION,
            duration_ms = elapsed_ms(start),
            "Esquema del almacén actualizado"
        );
        Ok(())
    }
}

/// Crea las tablas que faltan desde `version` hasta el esquema vigente.
fn upgrade(tx: &Transaction<'_>, version: u32) -> Result<(), VaultError> {
    if version == FIRST_SCHEMA_VERSION {
        tx.execute_batch(CREATE_CASES).map_err(|e| {
            migrate_failed("cases", Some(version), &e);
            VaultError::Write
        })?;
    }
    tx.execute_batch(CREATE_OUTBOX).map_err(|e| {
        migrate_failed("outbox", Some(version), &e);
        VaultError::Write
    })
}
