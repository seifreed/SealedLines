//! Esquema del almacén: creación, identidad y migraciones.
use super::{Failure, LOG_TARGET, Mode, Side, Vault, VaultError, error::sql_code};
use crate::clock::Stopwatch;
use rusqlite::Transaction;

/// Versiones del esquema que esta aplicación sabe abrir. Un almacén con otra
/// no llega a tener un valor de este tipo: se rechaza al leerla.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Schema {
    /// Solo la tabla de identidad.
    Identity,
    /// Identidad y expedientes.
    Cases,
    /// Identidad, expedientes y salidas reservadas: el esquema vigente.
    Outbox,
}

impl Schema {
    /// El esquema que deja `migrate`.
    pub(super) const CURRENT: Self = Self::Outbox;
    /// Todos, del más antiguo al vigente.
    const ALL: [Self; 3] = [Self::Identity, Self::Cases, Self::Outbox];

    /// Número con el que el almacén anota el esquema (`user_version`).
    pub(super) const fn number(self) -> u32 {
        match self {
            Self::Identity => 1,
            Self::Cases => 2,
            Self::Outbox => 3,
        }
    }
    /// Tablas que le faltan para ser el vigente, en el orden en que se
    /// crean: el paso que consta si falla y su sentencia.
    const fn missing_tables(self) -> &'static [(&'static str, &'static str)] {
        match self {
            Self::Identity => &[("cases", CREATE_CASES), ("outbox", CREATE_OUTBOX)],
            Self::Cases => &[("outbox", CREATE_OUTBOX)],
            Self::Outbox => &[],
        }
    }
    /// Esquema que anota ese número; `None` si esta versión no lo abre.
    fn numbered(number: u32) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|schema| schema.number() == number)
    }
}

/// Marca que identifica un almacén de SealedLines.
const MARKER: &str = "sealedlines-vault";
/// Donde SQLite guarda el número del esquema.
const VERSION_PRAGMA: &str = "user_version";

const CREATE_META: &str = "CREATE TABLE meta (id INTEGER PRIMARY KEY CHECK(id=1), marker TEXT NOT NULL, mode TEXT NOT NULL);";
const INSERT_META: &str = "INSERT INTO meta VALUES (1, ?1, ?2)";
const CREATE_CASES: &str = "CREATE TABLE cases (receipt_id TEXT PRIMARY KEY NOT NULL, label TEXT UNIQUE, revision INTEGER NOT NULL CHECK(revision>=0), state BLOB NOT NULL);";
const CREATE_OUTBOX: &str = "CREATE TABLE outbox (receipt_id TEXT NOT NULL REFERENCES cases(receipt_id) ON DELETE CASCADE, operation_id TEXT NOT NULL, bytes BLOB NOT NULL, written INTEGER NOT NULL DEFAULT 0 CHECK(written IN (0,1)), PRIMARY KEY(receipt_id,operation_id));";

/// Un paso de la migración no se completó: consta sin cambiar nada.
fn migrate_failed(step: &'static str, from: Schema, error: &rusqlite::Error) -> VaultError {
    tracing::error!(
        target: LOG_TARGET,
        event_name = "vault.migrate_failed",
        step,
        schema_from = from.number(),
        schema_to = Schema::CURRENT.number(),
        error_type = sql_code(error).as_str(),
        "No se pudo actualizar el esquema del almacén; no se ha cambiado nada"
    );
    VaultError::Write
}

fn version_rejected(mode: Mode, version: u32) -> VaultError {
    tracing::warn!(
        target: LOG_TARGET,
        event_name = "vault.open_rejected",
        mode = mode.name(),
        reason = "version",
        version,
        error_code = VaultError::Open.code(),
        "No se ha abierto el almacén"
    );
    VaultError::Open
}

/// Anota en la transacción el esquema que deja.
fn set_version(tx: &Transaction<'_>, schema: Schema) -> rusqlite::Result<()> {
    tx.pragma_update(None, VERSION_PRAGMA, schema.number())
}

impl<M: Side> Vault<M> {
    /// Deja en un almacén recién creado su identidad: marca, modo y el
    /// primer esquema, que es el que devuelve.
    pub(super) fn initialize(&mut self) -> Result<Schema, VaultError> {
        let created = Schema::Identity;
        let transaction = self.connection.transaction().map_err(|e| {
            Failure::Write {
                step: "create_begin",
                cause: &e,
            }
            .reported()
        })?;
        transaction.execute_batch(CREATE_META).map_err(|e| {
            Failure::Write {
                step: "create_schema",
                cause: &e,
            }
            .reported()
        })?;
        set_version(&transaction, created).map_err(|e| {
            Failure::Write {
                step: "create_schema",
                cause: &e,
            }
            .reported()
        })?;
        transaction
            .execute(INSERT_META, [MARKER, M::MODE.name()])
            .map_err(|e| {
                Failure::Write {
                    step: "create_meta",
                    cause: &e,
                }
                .reported()
            })?;
        transaction.commit().map_err(|e| {
            Failure::Write {
                step: "create_commit",
                cause: &e,
            }
            .reported()
        })?;
        Ok(created)
    }

    /// Esquema de un almacén que se abre, si esta versión lo admite.
    pub(super) fn stored_schema(&self) -> Result<Schema, VaultError> {
        let mode = self.mode();
        let version: u32 = self
            .connection
            .pragma_query_value(None, VERSION_PRAGMA, |r| r.get(0))
            .map_err(|e| {
                Failure::Open {
                    mode,
                    reason: "version",
                    error: VaultError::Open,
                    evidence: Some(sql_code(&e)),
                }
                .reported()
            })?;
        Schema::numbered(version).ok_or_else(|| version_rejected(mode, version))
    }

    /// Comprueba que el archivo es un almacén de SealedLines y del modo pedido.
    pub(super) fn check_identity(&self) -> Result<(), VaultError> {
        let mode = self.mode();
        let (marker, stored_mode): (String, String) = self
            .connection
            .query_row("SELECT marker, mode FROM meta WHERE id=1", [], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })
            .map_err(|e| {
                Failure::Open {
                    mode,
                    reason: "marker",
                    error: VaultError::Open,
                    evidence: Some(sql_code(&e)),
                }
                .reported()
            })?;
        if marker != MARKER {
            return Err(Failure::Open {
                mode,
                reason: "marker",
                error: VaultError::Open,
                evidence: None,
            }
            .reported());
        }
        if stored_mode != mode.name() {
            return Err(Failure::Open {
                mode,
                reason: "mode",
                error: VaultError::Mode,
                evidence: None,
            }
            .reported());
        }
        Ok(())
    }

    /// Lleva el almacén desde el esquema `from`, que es el que tiene, hasta el
    /// vigente, en una sola transacción: o queda al día o no cambia.
    pub(super) fn migrate(&mut self, from: Schema) -> Result<(), VaultError> {
        let missing = from.missing_tables();
        if missing.is_empty() {
            return Ok(());
        }
        let start = Stopwatch::start();
        let tx = self
            .connection
            .transaction()
            .map_err(|e| migrate_failed("begin", from, &e))?;
        for (step, create) in missing {
            tx.execute_batch(create)
                .map_err(|e| migrate_failed(step, from, &e))?;
        }
        set_version(&tx, Schema::CURRENT).map_err(|e| migrate_failed("version", from, &e))?;
        tx.commit()
            .map_err(|e| migrate_failed("commit", from, &e))?;
        tracing::info!(
            target: LOG_TARGET,
            event_name = "vault.migrate",
            schema_from = from.number(),
            schema_to = Schema::CURRENT.number(),
            duration_ms = start.elapsed_ms(),
            "Esquema del almacén actualizado"
        );
        Ok(())
    }
}
