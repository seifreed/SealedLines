//! Salidas reservadas: lo que se va a escribir fuera consta antes en el almacén.
use super::{Failure, LOG_TARGET, Side, Vault, VaultError};
use rusqlite::{OptionalExtension, Transaction};
use sealedlines_app::{OperationId, Reservation, ReservedOutput};
use sealedlines_protocol::Operation;

const READ_OUTPUT: &str = "SELECT bytes FROM outbox WHERE receipt_id=?1 AND operation_id=?2";

/// Reserva los bytes que una operación dejará fuera del almacén, dentro de la
/// transacción que guarda el caso. Repetir la misma reserva no cambia nada;
/// una distinta para la misma operación se rechaza.
pub(super) fn reserve_output(
    tx: &Transaction<'_>,
    id: &str,
    revision: u64,
    reservation: &Reservation<'_>,
) -> Result<(), VaultError> {
    let operation = reservation.operation_id.as_str();
    let bytes = reservation.bytes;
    let existing: Option<Vec<u8>> = tx
        .query_row(READ_OUTPUT, [id, operation], |r| r.get(0))
        .optional()
        .map_err(|e| {
            Failure::Write {
                step: "read_outbox",
                cause: &e,
            }
            .reported()
        })?;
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
    .map_err(|e| {
        Failure::Write {
            step: "write_outbox",
            cause: &e,
        }
        .reported()
    })?;
    Ok(())
}

/// Constancia de una salida ya reservada, una vez confirmada la transacción.
pub(super) fn announce_reservation(kind: Operation, revision: u64, bytes: usize) {
    tracing::debug!(
        target: LOG_TARGET,
        event_name = "outbox.reserve",
        kind = kind.as_str(),
        revision,
        bytes,
        "Salida reservada antes de escribir el archivo"
    );
}

impl<M: Side> Vault<M> {
    /// Bytes exactos de una salida reservada.
    pub(super) fn read_output(
        &self,
        id: &str,
        operation_id: &OperationId,
    ) -> Result<Vec<u8>, VaultError> {
        let bytes: Vec<u8> = self
            .connection
            .query_row(READ_OUTPUT, [id, operation_id.as_str()], |r| r.get(0))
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
                    Failure::Read {
                        step: "outbox",
                        cause: &e,
                    }
                    .reported()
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

    /// Anota que la salida reservada ya está escrita fuera del almacén.
    pub(super) fn mark_output_written(
        &mut self,
        id: &str,
        operation_id: &OperationId,
    ) -> Result<(), VaultError> {
        let changed = self
            .connection
            .execute(
                "UPDATE outbox SET written=1 WHERE receipt_id=?1 AND operation_id=?2",
                [id, operation_id.as_str()],
            )
            .map_err(|e| {
                Failure::Write {
                    step: "mark_written",
                    cause: &e,
                }
                .reported()
            })?;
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

    /// Salidas reservadas de un expediente, en orden estable.
    pub(super) fn list_outputs(&self, id: &str) -> Result<Vec<ReservedOutput>, VaultError> {
        let mut query = self
            .connection
            .prepare(
                "SELECT operation_id,written FROM outbox WHERE receipt_id=?1 ORDER BY operation_id",
            )
            .map_err(|e| {
                Failure::Read {
                    step: "operations",
                    cause: &e,
                }
                .reported()
            })?;
        let operations: Vec<ReservedOutput> = query
            .query_map([id], |r| {
                Ok(ReservedOutput {
                    operation_id: OperationId::from_stored(r.get(0)?),
                    written: r.get(1)?,
                })
            })
            .map_err(|e| {
                Failure::Read {
                    step: "operations",
                    cause: &e,
                }
                .reported()
            })?
            .collect::<Result<_, _>>()
            .map_err(|e| {
                Failure::Read {
                    step: "operations",
                    cause: &e,
                }
                .reported()
            })?;
        tracing::trace!(
            target: LOG_TARGET,
            event_name = "outbox.list",
            count = operations.len(),
            "Salidas del caso enumeradas"
        );
        Ok(operations)
    }
}
