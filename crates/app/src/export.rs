//! Salida de una operación ya decidida: comprometerla en el almacén antes de
//! escribirla y dejarla pendiente si el archivo no llega a constar.
use super::{
    LOG_TARGET,
    error::AppError,
    operation::{OperationId, Reservation},
    ports::{Exchange, Mode, WriteStep},
};
use sealedlines_protocol::{Issued, SourceCase, codes};
use std::path::Path;

/// Cómo terminó una salida revisada por la persona.
#[derive(Debug, PartialEq, Eq)]
pub enum ExportResult {
    /// La persona canceló antes de comprometer nada.
    Cancelled,
    /// La fuente denegó la petición: no hay salida.
    Denied,
    /// Archivo escrito y anotado.
    Written {
        /// Recibo del expediente.
        receipt_id: String,
        /// Salida reservada dentro de él.
        operation_id: OperationId,
    },
    /// Salida comprometida cuyo archivo no consta: puede repetirse.
    Pending {
        /// Recibo del expediente.
        receipt_id: String,
        /// Salida reservada dentro de él.
        operation_id: OperationId,
    },
    /// Salida comprometida y guardada para mostrarla como códigos, sin archivo.
    Reserved {
        /// Recibo del expediente.
        receipt_id: String,
        /// Salida reservada dentro de él.
        operation_id: OperationId,
    },
}

/// Medio elegido por la persona para una salida ya revisada.
#[derive(Clone, Copy)]
pub enum Output<'a> {
    /// Archivo de intercambio en la ruta elegida en el diálogo nativo.
    File(&'a Path),
    /// Códigos en pantalla: se reserva la salida y no se escribe ningún archivo.
    Codes,
}

/// Antes de comprometer nada: una salida que no cabe en códigos no se reserva.
pub(super) fn fits(output: Output<'_>, length: usize) -> Result<(), AppError> {
    if matches!(output, Output::Codes)
        && let Err(error) = codes::check_size(length)
    {
        tracing::warn!(
            target: LOG_TARGET,
            event_name = "codes.rejected",
            reason = "size",
            bytes = length,
            limit = codes::MAX_TRANSFER,
            error_code = error.code(),
            "La salida no cabe en un envío por códigos; no se ha reservado"
        );
        return Err(error.into());
    }
    Ok(())
}

/// Compromete una entrega recién firmada: guarda el expediente con la salida
/// reservada en la misma transacción y después la saca por el medio elegido.
/// La salida se llama como la operación: la entrega inicial lleva su propio
/// nombre y una ampliación el de la petición a la que responde.
pub(super) fn commit(
    ports: &mut Exchange<'_>,
    source: &SourceCase,
    issued: &Issued,
    output: Output<'_>,
) -> Result<ExportResult, AppError> {
    fits(output, issued.bytes.len())?;
    let operation_id = OperationId::of_issued(issued);
    ports.store.save_source(
        source,
        Some(Reservation {
            operation_id: &operation_id,
            kind: operation_id.kind(Mode::Source),
            bytes: &issued.bytes,
        }),
    )?;
    publish(ports, source.receipt_id(), &operation_id, output)
}

/// Saca del almacén una salida ya reservada: como códigos queda reservada;
/// como archivo se escribe y, solo entonces, se anota como escrita. Deja el
/// único evento de la aplicación sobre una exportación: escrita o pendiente.
pub(super) fn publish(
    ports: &mut Exchange<'_>,
    id: &str,
    operation_id: &OperationId,
    output: Output<'_>,
) -> Result<ExportResult, AppError> {
    let bytes = ports.store.reserved(id, operation_id)?;
    let Output::File(path) = output else {
        // Nada se escribe: la salida queda guardada y sin marcar como escrita.
        return Ok(ExportResult::Reserved {
            receipt_id: id.into(),
            operation_id: operation_id.clone(),
        });
    };
    let pending = || ExportResult::Pending {
        receipt_id: id.into(),
        operation_id: operation_id.clone(),
    };
    if let Err(failure) = ports.files.write_new(path, &bytes) {
        write_failed(failure.step, failure.kind);
        return Ok(pending());
    }
    // El motivo exacto ya lo registra el almacén; aquí consta la consecuencia.
    if let Err(error) = ports.store.mark_written(id, operation_id) {
        tracing::warn!(
            target: LOG_TARGET,
            event_name = "delivery.pending",
            step = "mark_written",
            error_code = error.code(),
            "Archivo escrito sin poder anotarlo; la salida queda pendiente"
        );
        return Ok(pending());
    }
    tracing::info!(
        target: LOG_TARGET,
        event_name = "delivery.written",
        bytes = bytes.len(),
        "Archivo de intercambio escrito"
    );
    Ok(ExportResult::Written {
        receipt_id: id.into(),
        operation_id: operation_id.clone(),
    })
}

/// Único registro de una escritura fallida: el paso y el tipo de error.
fn write_failed(step: WriteStep, kind: std::io::ErrorKind) {
    if step == WriteStep::Persist && kind == std::io::ErrorKind::AlreadyExists {
        tracing::warn!(
            target: LOG_TARGET,
            event_name = "file.overwrite_refused",
            step = step.name(),
            error_type = ?kind,
            "El destino ya existe y no se sustituye; la salida queda pendiente"
        );
    } else {
        tracing::warn!(
            target: LOG_TARGET,
            event_name = "delivery.pending",
            step = step.name(),
            error_type = ?kind,
            "No se pudo escribir el archivo; la salida queda pendiente"
        );
    }
}
