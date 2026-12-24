//! Salidas ya reservadas: volver a enseñarlas, exportarlas otra vez o
//! mostrarlas como códigos. Nunca se firma de nuevo.
use super::{
    LOG_TARGET, codes,
    error::AppError,
    export::{ExportResult, Output, Reserved, fits, publish},
    operation::OperationId,
    ports::{AnyStore, CaseIndex, CodeDrawer, Exchange, Mode},
};
use sealedlines_protocol::{Envelope, Error, Operation, VisibleLine, codes::Matrix};

/// Lo que una salida reservada dejaría a la vista si se exporta otra vez.
pub enum RetryPreview {
    /// Petición del lector.
    Request {
        /// Posición que pide.
        position: u16,
    },
    /// Entrega de la fuente.
    Delivery {
        /// Tramo del expediente con solo esas posiciones a la vista.
        lines: Vec<VisibleLine>,
        /// Posiciones que la entrega revela.
        positions: Vec<u16>,
    },
}

/// Salida reservada lista para mostrarse como códigos.
pub struct ReservedCodes {
    /// Qué es la salida.
    pub kind: Operation,
    /// Tamaño de la salida, en bytes.
    pub size: usize,
    /// Un código por trama, en orden.
    pub frames: Vec<Matrix>,
}

/// Una salida reservada por este mismo almacén no supera sus comprobaciones:
/// fallo de integridad de datos propios, anotado una sola vez con el paso.
fn outbox_mismatch(mode: Mode, step: &'static str, error: Error) -> Error {
    tracing::error!(
        target: LOG_TARGET,
        event_name = "delivery.retry_mismatch",
        mode = mode.name(),
        step,
        error_code = error.code(),
        "La salida reservada no supera la comprobación con el estado del caso"
    );
    error
}

/// Exporta otra vez una salida reservada, solo si es exactamente la que el
/// expediente volvería a emitir. Sin medio, la persona canceló.
pub fn retry_export(
    ports: &mut Exchange<'_, AnyStore<'_>>,
    id: &str,
    operation_id: &OperationId,
    output: Option<Output<'_>>,
) -> Result<ExportResult, AppError> {
    let Some(output) = output else {
        return Ok(ExportResult::Cancelled);
    };
    let bytes = ports.store.index().reserved(id, operation_id)?;
    fits(output, bytes.len())?;
    check_reserved(ports.store, id, operation_id, &bytes)?;
    let reserved = Reserved {
        receipt_id: id,
        operation_id,
        bytes: &bytes,
    };
    publish(ports.store.index_mut(), ports.files, &reserved, output)
}

/// La salida reservada debe ser exactamente la que el caso volvería a emitir.
fn check_reserved(
    store: &AnyStore<'_>,
    id: &str,
    operation_id: &OperationId,
    bytes: &[u8],
) -> Result<(), AppError> {
    let mode = store.mode();
    let mismatch = |step: &'static str, error: Error| outbox_mismatch(mode, step, error);
    match store {
        // El lector solo reserva peticiones.
        AnyStore::Viewer(store) => {
            let case = store.load_viewer(id)?;
            let request = Envelope::read(bytes).map_err(|e| mismatch("document", e))?;
            let position = request
                .slot()
                .ok_or_else(|| mismatch("slot", Error::Format))?;
            if case.request_bytes(position)? != bytes {
                return Err(mismatch("state", Error::RequestMismatch).into());
            }
        }
        // La fuente, la entrega inicial y las ampliaciones.
        AnyStore::Source(store) => {
            let case = store.load_source(id)?;
            if case.retry_export(operation_id.answered_request())? != bytes {
                return Err(mismatch("state", Error::Profile).into());
            }
        }
    }
    Ok(())
}

/// Vuelve a leer una salida reservada antes de exportarla otra vez. La
/// reservó este almacén: si no supera sus propias comprobaciones es un fallo
/// de integridad, anotado una vez.
pub fn preview_retry(
    store: &AnyStore<'_>,
    id: &str,
    operation_id: &OperationId,
) -> Result<RetryPreview, AppError> {
    let bytes = store.index().reserved(id, operation_id)?;
    let mode = store.mode();
    let envelope = Envelope::read(&bytes).map_err(|e| outbox_mismatch(mode, "document", e))?;
    match store {
        AnyStore::Viewer(_) => {
            let position = envelope
                .slot()
                .ok_or_else(|| outbox_mismatch(mode, "slot", Error::Format))?;
            Ok(RetryPreview::Request { position })
        }
        // Entrega reservada, comprobada otra vez con la clave del propio
        // expediente. La guardó este almacén: su rechazo no es un aviso.
        AnyStore::Source(store) => {
            let source = store.load_source(id)?;
            let verified = source
                .verify_reserved(&envelope)
                .map_err(|e| outbox_mismatch(mode, "verify", e))?;
            let positions = verified.positions();
            Ok(RetryPreview::Delivery {
                lines: source.span_with(&positions),
                positions,
            })
        }
    }
}

/// Bytes exactos de una salida reservada, como códigos para la cámara del
/// otro equipo. No escribe ningún archivo ni la marca como escrita.
pub fn reserved_codes(
    store: &dyn CaseIndex,
    drawer: &dyn CodeDrawer,
    id: &str,
    operation_id: &OperationId,
) -> Result<ReservedCodes, AppError> {
    let bytes = store.reserved(id, operation_id)?;
    let frames = codes::draw(drawer, &bytes)?;
    let kind = Envelope::read(&bytes)?.kind();
    Ok(ReservedCodes {
        kind,
        size: bytes.len(),
        frames,
    })
}
