//! Salida de una operación ya decidida: comprometerla en el almacén antes de
//! escribirla y dejarla pendiente si el archivo no llega a constar.
use super::{
    LOG_TARGET,
    cases::Outcome,
    error::AppError,
    operation::{OperationId, Reservation},
    ports::{CaseIndex, Exchange, ExchangeFiles, Mode, SourceStore, WriteStep},
};
use sealedlines_protocol::{Issued, SourceCase, codes};
use std::path::Path;

/// Cómo terminó una salida revisada por la persona, una vez elegido el
/// medio. Que la persona cancele antes de elegirlo no llega aquí: lo sabe
/// quien le pregunta.
#[derive(Debug, PartialEq, Eq)]
pub enum ExportResult {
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

/// El archivo que la persona eligió para guardar ya existe. El diálogo del
/// sistema ofrece reemplazarlo, pero una salida nunca sustituye un archivo
/// ([`ExchangeFiles::write_new`]): se dice aquí, antes de firmar o reservar
/// nada, en vez de dejar una salida pendiente que nadie pidió. Deja el único
/// evento del rechazo.
pub fn destination_taken(files: &dyn ExchangeFiles, path: &Path) -> bool {
    let taken = files.is_taken(path);
    if taken {
        tracing::warn!(
            target: LOG_TARGET,
            event_name = "file.overwrite_refused",
            step = "choose",
            "El destino elegido ya existe y no se sustituye; no se ha comprometido nada"
        );
    }
    taken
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
/// nombre y una ampliación el de la petición a la que responde. Devuelve el
/// expediente que guardó junto a cómo terminó la salida.
pub(super) fn commit(
    ports: &mut Exchange<'_, dyn SourceStore + '_>,
    source: SourceCase,
    issued: &Issued,
    output: Output<'_>,
) -> Result<Outcome<SourceCase, ExportResult>, AppError> {
    fits(output, issued.bytes.len())?;
    let operation_id = OperationId::of_issued(issued);
    ports.store.save_source(
        &source,
        Some(Reservation {
            operation_id: &operation_id,
            kind: operation_id.kind(Mode::Source),
            bytes: &issued.bytes,
        }),
    )?;
    let reserved = Reserved {
        receipt_id: source.receipt_id(),
        operation_id: &operation_id,
        bytes: &issued.bytes,
    };
    let result = publish(ports.store, ports.files, &reserved, output);
    Ok(Outcome {
        case: source,
        result,
    })
}

/// Salida que ya consta en el almacén, con los bytes exactos que guarda:
/// quien la reservó o quien la acaba de leer de él.
pub(super) struct Reserved<'a> {
    /// Recibo del expediente.
    pub(super) receipt_id: &'a str,
    /// Salida reservada dentro de él.
    pub(super) operation_id: &'a OperationId,
    /// Bytes reservados.
    pub(super) bytes: &'a [u8],
}

/// Saca del almacén una salida ya reservada: como códigos queda reservada;
/// como archivo se escribe y, solo entonces, se anota como escrita. Deja el
/// único evento de la aplicación sobre una exportación: escrita o pendiente.
///
/// No falla: la salida ya está comprometida, así que un archivo que no llega
/// a constar es un resultado (`Pending`) y no un error. Quien la comprometió
/// puede dar por hecho lo que sigue, como marcar emitido el borrador.
pub(super) fn publish(
    index: &mut dyn CaseIndex,
    files: &dyn ExchangeFiles,
    reserved: &Reserved<'_>,
    output: Output<'_>,
) -> ExportResult {
    let Reserved {
        receipt_id: id,
        operation_id,
        bytes,
    } = *reserved;
    let Output::File(path) = output else {
        // Nada se escribe: la salida queda guardada y sin marcar como escrita.
        return ExportResult::Reserved {
            receipt_id: id.into(),
            operation_id: operation_id.clone(),
        };
    };
    let pending = || ExportResult::Pending {
        receipt_id: id.into(),
        operation_id: operation_id.clone(),
    };
    if let Err(failure) = files.write_new(path, bytes) {
        write_failed(failure.step, failure.kind);
        return pending();
    }
    // El motivo exacto ya lo registra el almacén; aquí consta la consecuencia.
    if let Err(error) = index.mark_written(id, operation_id) {
        tracing::warn!(
            target: LOG_TARGET,
            event_name = "delivery.pending",
            step = "mark_written",
            error_code = error.code(),
            "Archivo escrito sin poder anotarlo; la salida queda pendiente"
        );
        return pending();
    }
    tracing::info!(
        target: LOG_TARGET,
        event_name = "delivery.written",
        bytes = bytes.len(),
        "Archivo de intercambio escrito"
    );
    ExportResult::Written {
        receipt_id: id.into(),
        operation_id: operation_id.clone(),
    }
}

/// Único registro de una escritura fallida: el paso y el tipo de error.
fn write_failed(step: WriteStep, kind: std::io::ErrorKind) {
    if step == WriteStep::Publish && kind == std::io::ErrorKind::AlreadyExists {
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
