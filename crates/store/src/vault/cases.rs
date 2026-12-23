//! Casos guardados: escritura con control de revisión, carga, listado y borrado.
use super::{
    Failure, LOG_TARGET, Mode, Vault, VaultError,
    outbox::{announce_reservation, reserve_output},
};
use rusqlite::{OptionalExtension, Transaction};
use sealedlines_app::{
    OperationId, Reservation, ReservedOutput,
    ports::{CaseEntry, CaseStore},
};
use sealedlines_protocol::{SourceCase, ViewerCase};
use zeroize::Zeroizing;

/// Casos que entrega cada página de `list_cases`.
const CASES_PER_PAGE: usize = 100;

const READ_CASE: &str = "SELECT revision,state FROM cases WHERE receipt_id=?1";
const WRITE_CASE: &str = "INSERT INTO cases VALUES (?1,?2,?3,?4) ON CONFLICT(receipt_id) DO UPDATE SET label=excluded.label,revision=excluded.revision,state=excluded.state";
const LIST_CASES: &str =
    "SELECT receipt_id,label FROM cases ORDER BY receipt_id LIMIT ?1 OFFSET ?2";
const CONTAINS_CASE: &str = "SELECT EXISTS(SELECT 1 FROM cases WHERE receipt_id=?1)";
const LABEL_IN_USE: &str = "SELECT EXISTS(SELECT 1 FROM cases WHERE label=?1)";

/// Solo se admite repetir la misma escritura o avanzar una revisión.
/// `revision` es la del expediente tal como la guarda SQLite.
fn refuse_stale_write(
    tx: &Transaction<'_>,
    id: &str,
    revision: i64,
    state: &[u8],
) -> Result<(), VaultError> {
    let old: Option<(i64, Vec<u8>)> = tx
        .query_row(READ_CASE, [id], |r| Ok((r.get(0)?, r.get(1)?)))
        .optional()
        .map_err(|e| {
            Failure::Write {
                step: "read_case",
                cause: &e,
            }
            .reported()
        })?;
    let Some((old_revision, old_state)) = old else {
        return Ok(());
    };
    let old_state = Zeroizing::new(old_state);
    let repeated = old_revision == revision && old_state.as_slice() == state;
    let next = old_revision.checked_add(1) == Some(revision);
    if !repeated && !next {
        tracing::warn!(
            target: LOG_TARGET,
            event_name = "vault.stale_write",
            revision,
            error_code = VaultError::Write.code(),
            "Escritura obsoleta rechazada: el caso cambió desde que se cargó"
        );
        return Err(VaultError::Write);
    }
    Ok(())
}

/// Fila de un caso: lo que el almacén guarda de un expediente.
struct CaseRow<'a> {
    /// Identificador del recibo.
    id: &'a str,
    /// Etiqueta del destinatario; solo la fuente la tiene.
    label: Option<&'a str>,
    /// Revisión del expediente.
    revision: u64,
    /// Instantánea completa.
    state: &'a [u8],
}

impl Vault {
    /// Guarda el caso y, si la hay, su salida reservada en una sola
    /// transacción.
    fn save(
        &mut self,
        row: &CaseRow<'_>,
        reservation: Option<Reservation<'_>>,
    ) -> Result<(), VaultError> {
        let CaseRow {
            id,
            label,
            revision,
            state,
        } = *row;
        // SQLite guarda enteros con signo: la revisión se convierte una vez.
        let stored_revision = i64::try_from(revision).map_err(|_| {
            Failure::Encode {
                step: "revision",
                cause: None,
            }
            .reported()
        })?;
        let tx = self.connection.transaction().map_err(|e| {
            Failure::Write {
                step: "begin",
                cause: &e,
            }
            .reported()
        })?;
        refuse_stale_write(&tx, id, stored_revision, state)?;
        tx.execute(
            WRITE_CASE,
            rusqlite::params![id, label, stored_revision, state],
        )
        .map_err(|e| {
            Failure::Write {
                step: "write_case",
                cause: &e,
            }
            .reported()
        })?;
        if let Some(reservation) = reservation {
            reserve_output(&tx, id, revision, &reservation)?;
        }
        tx.commit().map_err(|e| {
            Failure::Write {
                step: "commit",
                cause: &e,
            }
            .reported()
        })?;
        tracing::debug!(
            target: LOG_TARGET,
            event_name = "vault.save",
            revision,
            bytes = state.len(),
            "Caso guardado"
        );
        if let Some(reservation) = reservation {
            announce_reservation(reservation.kind, revision, reservation.bytes.len());
        }
        Ok(())
    }

    /// Consulta de existencia con un único parámetro de texto.
    fn exists(&self, query: &str, step: &'static str, value: &str) -> Result<bool, VaultError> {
        self.connection
            .query_row(query, [value], |r| r.get(0))
            .map_err(|e| Failure::Read { step, cause: &e }.reported())
    }

    /// Revisión y estado guardados de un caso.
    fn load(&self, id: &str) -> Result<(u64, Zeroizing<Vec<u8>>), VaultError> {
        let (revision, bytes): (i64, Vec<u8>) = self
            .connection
            .query_row(READ_CASE, [id], |r| Ok((r.get(0)?, r.get(1)?)))
            .map_err(|e| self.load_failed(&e))?;
        let bytes = Zeroizing::new(bytes);
        Ok((
            u64::try_from(revision)
                .map_err(|_| Failure::Integrity { step: "revision" }.reported())?,
            bytes,
        ))
    }

    /// Deja constancia de por qué no se pudo leer un caso.
    fn load_failed(&self, error: &rusqlite::Error) -> VaultError {
        if !matches!(error, rusqlite::Error::QueryReturnedNoRows) {
            return Failure::Read {
                step: "case",
                cause: error,
            }
            .reported();
        }
        tracing::warn!(
            target: LOG_TARGET,
            event_name = "case.not_found",
            mode = self.mode.name(),
            error_code = VaultError::Open.code(),
            "El caso pedido no está en el almacén"
        );
        VaultError::Open
    }

    /// El caso restaurado debe ser el que el almacén dice haber guardado.
    fn confirm_loaded(
        &self,
        expected: (&str, u64),
        restored: (&str, u64),
        bytes: usize,
    ) -> Result<(), VaultError> {
        if restored.0 != expected.0 {
            return Err(Failure::Integrity { step: "id" }.reported());
        }
        if restored.1 != expected.1 {
            return Err(Failure::Integrity { step: "revision" }.reported());
        }
        tracing::debug!(
            target: LOG_TARGET,
            event_name = "case.load",
            mode = self.mode.name(),
            revision = expected.1,
            bytes,
            "Caso cargado"
        );
        Ok(())
    }
}

impl CaseStore for Vault {
    fn mode(&self) -> Mode {
        self.mode
    }

    fn save_source(
        &mut self,
        case: &SourceCase,
        reservation: Option<Reservation<'_>>,
    ) -> Result<(), VaultError> {
        self.require(Mode::Source)?;
        let state = case.snapshot().map_err(|e| {
            Failure::Encode {
                step: "snapshot",
                cause: Some(e),
            }
            .reported()
        })?;
        let row = CaseRow {
            id: case.receipt_id(),
            label: Some(case.recipient_label()),
            revision: case.revision(),
            state: &state,
        };
        self.save(&row, reservation)
    }

    fn save_viewer(
        &mut self,
        case: &ViewerCase,
        reservation: Option<Reservation<'_>>,
    ) -> Result<(), VaultError> {
        self.require(Mode::Viewer)?;
        let state = case.snapshot().map_err(|e| {
            Failure::Encode {
                step: "snapshot",
                cause: Some(e),
            }
            .reported()
        })?;
        let row = CaseRow {
            id: case.receipt_id(),
            label: None,
            revision: case.revision(),
            state: &state,
        };
        self.save(&row, reservation)
    }

    fn load_source(&self, id: &str) -> Result<SourceCase, VaultError> {
        self.require(Mode::Source)?;
        let (revision, bytes) = self.load(id)?;
        let case =
            SourceCase::restore(&bytes).map_err(|e| Failure::Restore { cause: e }.reported())?;
        self.confirm_loaded(
            (id, revision),
            (case.receipt_id(), case.revision()),
            bytes.len(),
        )?;
        Ok(case)
    }

    fn load_viewer(&self, id: &str) -> Result<ViewerCase, VaultError> {
        self.require(Mode::Viewer)?;
        let (revision, bytes) = self.load(id)?;
        let case =
            ViewerCase::restore(&bytes).map_err(|e| Failure::Restore { cause: e }.reported())?;
        self.confirm_loaded(
            (id, revision),
            (case.receipt_id(), case.revision()),
            bytes.len(),
        )?;
        Ok(case)
    }

    fn list_cases(&self, page: usize) -> Result<Vec<CaseEntry>, VaultError> {
        let limit = i64::try_from(CASES_PER_PAGE).map_err(|_| VaultError::Open)?;
        let offset = page
            .checked_mul(CASES_PER_PAGE)
            .and_then(|n| i64::try_from(n).ok())
            .ok_or(VaultError::Open)?;
        let mut statement = self.connection.prepare(LIST_CASES).map_err(|e| {
            Failure::Read {
                step: "list_cases",
                cause: &e,
            }
            .reported()
        })?;
        let cases: Vec<CaseEntry> = statement
            .query_map([limit, offset], |r| {
                Ok(CaseEntry {
                    id: r.get(0)?,
                    label: r.get(1)?,
                })
            })
            .map_err(|e| {
                Failure::Read {
                    step: "list_cases",
                    cause: &e,
                }
                .reported()
            })?
            .collect::<Result<_, _>>()
            .map_err(|e| {
                Failure::Read {
                    step: "list_cases",
                    cause: &e,
                }
                .reported()
            })?;
        tracing::trace!(
            target: LOG_TARGET,
            event_name = "case.list",
            page,
            count = cases.len(),
            "Casos enumerados"
        );
        Ok(cases)
    }

    fn contains_case(&self, id: &str) -> Result<bool, VaultError> {
        self.exists(CONTAINS_CASE, "contains_case", id)
    }

    fn label_in_use(&self, label: &str) -> Result<bool, VaultError> {
        self.exists(LABEL_IN_USE, "label_in_use", label)
    }

    fn delete_case(&mut self, id: &str) -> Result<(), VaultError> {
        let rows = self
            .connection
            .execute("DELETE FROM cases WHERE receipt_id=?1", [id])
            .map_err(|e| {
                Failure::Write {
                    step: "delete_case",
                    cause: &e,
                }
                .reported()
            })?;
        if rows == 0 {
            // Nada que borrar: no se anuncia un borrado que no ha ocurrido.
            tracing::warn!(
                target: LOG_TARGET,
                event_name = "case.not_found",
                mode = self.mode.name(),
                step = "delete",
                "El caso que se pidió borrar no está en el almacén"
            );
        } else {
            tracing::info!(
                target: LOG_TARGET,
                event_name = "case.delete",
                mode = self.mode.name(),
                rows,
                "Caso borrado del almacén"
            );
        }
        Ok(())
    }

    fn reserved(&self, id: &str, operation_id: &OperationId) -> Result<Vec<u8>, VaultError> {
        self.read_output(id, operation_id)
    }

    fn mark_written(&mut self, id: &str, operation_id: &OperationId) -> Result<(), VaultError> {
        self.mark_output_written(id, operation_id)
    }

    fn outputs(&self, id: &str) -> Result<Vec<ReservedOutput>, VaultError> {
        self.list_outputs(id)
    }
}
