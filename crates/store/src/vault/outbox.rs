//! Salidas reservadas: lo que se va a escribir fuera consta antes en el almacén.
use super::{Failure, LOG_TARGET, Mode, Vault, VaultError};
use rusqlite::{OptionalExtension, Transaction};
use sealedlines_protocol::{Operation, SourceCase, ViewerCase};

const READ_OUTPUT: &str = "SELECT bytes FROM outbox WHERE receipt_id=?1 AND operation_id=?2";

/// Reserva los bytes que una operación dejará fuera del almacén, dentro de la
/// transacción que guarda el caso. Repetir la misma reserva no cambia nada;
/// una distinta para la misma operación se rechaza.
pub(super) fn reserve_output(
    tx: &Transaction<'_>,
    id: &str,
    revision: i64,
    operation: &str,
    bytes: &[u8],
) -> Result<(), VaultError> {
    let existing: Option<Vec<u8>> = tx
        .query_row(READ_OUTPUT, [id, operation], |r| r.get(0))
        .optional()
        .map_err(|e| Failure::write("read_outbox", &e).reported())?;
    if existing.as_ref().is_some_and(|b| b != bytes) {
        tracing::error!(
            target: LOG_TARGET,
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
    .map_err(|e| Failure::write("write_outbox", &e).reported())?;
    Ok(())
}

fn reserved(kind: Operation, revision: u64, bytes: usize) {
    tracing::debug!(
        target: LOG_TARGET,
        event_name = "outbox.reserve",
        kind = kind.as_str(),
        revision,
        bytes,
        "Salida reservada antes de escribir el archivo"
    );
}

impl Vault {
    pub(crate) fn reserve_source(
        &mut self,
        case: &SourceCase,
        request: Option<&str>,
    ) -> Result<String, VaultError> {
        self.require(Mode::Source)?;
        let state = case
            .snapshot()
            .map_err(|e| Failure::encode("snapshot", Some(e)).reported())?;
        let bytes = case
            .retry_export(request)
            .map_err(|e| Failure::encode("export", Some(e)).reported())?;
        // La entrega inicial no responde a ninguna petición: su operación
        // lleva el nombre de la propia entrega.
        let operation = request.unwrap_or(Operation::Initial.as_str());
        self.save(
            case.receipt_id(),
            Some(case.recipient_label()),
            case.revision(),
            &state,
            Some((operation, &bytes)),
        )?;
        let kind = if request.is_some() {
            Operation::Grant
        } else {
            Operation::Initial
        };
        reserved(kind, case.revision(), bytes.len());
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
            .map_err(|e| Failure::encode("snapshot", Some(e)).reported())?;
        let bytes = case
            .request_bytes(position)
            .map_err(|e| Failure::encode("request", Some(e)).reported())?;
        let envelope =
            sealedlines_protocol::read_document(sealedlines_protocol::Document::Envelope, bytes)
                .map_err(|e| Failure::encode("envelope", Some(e)).reported())?;
        let operation = envelope["requestId"]
            .as_str()
            .ok_or_else(|| Failure::encode("request_id", None).reported())?;
        self.save(
            case.receipt_id(),
            None,
            case.revision(),
            &state,
            Some((operation, bytes)),
        )?;
        reserved(Operation::Request, case.revision(), bytes.len());
        Ok(operation.into())
    }

    pub(crate) fn outbox(&self, id: &str, operation: &str) -> Result<Vec<u8>, VaultError> {
        let bytes: Vec<u8> = self
            .connection
            .query_row(READ_OUTPUT, [id, operation], |r| r.get(0))
            .map_err(|e| {
                if matches!(e, rusqlite::Error::QueryReturnedNoRows) {
                    tracing::warn!(
                        target: LOG_TARGET,
                        event_name = "outbox.not_found",
                        error_code = VaultError::Open.code(),
                        "No hay una salida reservada para esa operación"
                    );
                    VaultError::Open
                } else {
                    Failure::read("outbox", &e).reported()
                }
            })?;
        tracing::debug!(
            target: LOG_TARGET,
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
            .map_err(|e| Failure::write("mark_written", &e).reported())?;
        if changed != 1 {
            tracing::error!(
                target: LOG_TARGET,
                event_name = "outbox.mark_failed",
                rows = changed,
                error_code = VaultError::Write.code(),
                "La salida no pudo marcarse como escrita"
            );
            return Err(VaultError::Write);
        }
        tracing::debug!(
            target: LOG_TARGET,
            event_name = "outbox.mark_written",
            "Salida marcada como escrita"
        );
        Ok(())
    }

    pub(crate) fn operations(&self, id: &str) -> Result<Vec<(String, bool)>, VaultError> {
        let mut query = self
            .connection
            .prepare(
                "SELECT operation_id,written FROM outbox WHERE receipt_id=?1 ORDER BY operation_id",
            )
            .map_err(|e| Failure::read("operations", &e).reported())?;
        let operations: Vec<(String, bool)> = query
            .query_map([id], |r| Ok((r.get(0)?, r.get(1)?)))
            .map_err(|e| Failure::read("operations", &e).reported())?
            .collect::<Result<_, _>>()
            .map_err(|e| Failure::read("operations", &e).reported())?;
        tracing::trace!(
            target: LOG_TARGET,
            event_name = "outbox.list",
            count = operations.len(),
            "Salidas del caso enumeradas"
        );
        Ok(operations)
    }
}
