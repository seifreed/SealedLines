//! Salidas ya reservadas: volver a enseñarlas, exportarlas otra vez o
//! mostrarlas como códigos. Nunca se firma de nuevo.
use super::{
    LOG_TARGET,
    error::{AppError, Malformed},
    export::{ExportResult, Output, fits, publish, resolved},
    ports::{CaseStore, Exchange, Mode},
};
use sealedlines_protocol::{
    Document, Error, FrozenLine, Operation,
    codes::{self, Matrix},
    read_document, verify_stored,
};
use serde_json::Value;

/// Lo que una salida reservada dejaría a la vista si se exporta otra vez.
pub enum RetryPreview {
    /// Petición del lector: la posición que pide.
    Request { position: u16 },
    /// Entrega de la fuente: su tramo y las posiciones que revela.
    Delivery {
        lines: Vec<FrozenLine>,
        positions: Vec<u16>,
    },
}

/// Salida reservada lista para mostrarse como códigos.
pub struct ReservedCodes {
    pub kind: Operation,
    /// Tamaño de la salida, en bytes.
    pub size: usize,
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

/// Qué es una salida reservada, por el modo del almacén y el nombre de su
/// operación: el lector solo reserva peticiones; en la fuente, la entrega
/// inicial lleva el nombre de la propia entrega y cada ampliación, el de la
/// petición a la que responde.
pub fn operation_kind(mode: Mode, operation: &str) -> Operation {
    match mode {
        Mode::Viewer => Operation::Request,
        Mode::Source if operation == Operation::Initial.as_str() => Operation::Initial,
        Mode::Source => Operation::Grant,
    }
}

/// Posición que pide el sobre de una petición.
fn requested_slot(envelope: &Value) -> Option<u16> {
    envelope["slot"]
        .as_u64()
        .and_then(|slot| u16::try_from(slot).ok())
}

/// Exporta otra vez una salida reservada, solo si es exactamente la que el
/// expediente volvería a emitir. Sin medio, la persona canceló.
pub fn retry_export(
    ports: &mut Exchange<'_>,
    id: &str,
    operation: &str,
    output: Option<Output<'_>>,
) -> Result<ExportResult, AppError> {
    let Some(output) = output else {
        return Ok(resolved!("delivery.retry", ExportResult::Cancelled));
    };
    let bytes = ports.store.outbox(id, operation)?;
    fits(output, bytes.len())?;
    check_reserved(&*ports.store, id, operation, &bytes)?;
    let result = publish(ports, id, operation, output)?;
    Ok(resolved!("delivery.retry", result))
}

/// La salida reservada debe ser exactamente la que el caso volvería a emitir.
fn check_reserved(
    store: &dyn CaseStore,
    id: &str,
    operation: &str,
    bytes: &[u8],
) -> Result<(), AppError> {
    let mode = store.mode();
    let mismatch = |step: &'static str, error: Error| outbox_mismatch(mode, step, error);
    let kind = operation_kind(mode, operation);
    if kind == Operation::Request {
        let case = store.load_viewer(id)?;
        let request =
            read_document(Document::Envelope, bytes).map_err(|e| mismatch("document", e))?;
        let position = requested_slot(&request).ok_or_else(|| mismatch("slot", Error::Format))?;
        if case.request_bytes(position)? != bytes {
            return Err(mismatch("state", Error::RequestMismatch).into());
        }
    } else {
        let case = store.load_source(id)?;
        let request = (kind == Operation::Grant).then_some(operation);
        if case.retry_export(request)? != bytes {
            return Err(mismatch("state", Error::Profile).into());
        }
    }
    Ok(())
}

/// Vuelve a leer una salida reservada antes de exportarla otra vez. La
/// reservó este almacén: si no supera sus propias comprobaciones es un fallo
/// de integridad, anotado una vez.
pub fn preview_retry(
    store: &dyn CaseStore,
    id: &str,
    operation: &str,
) -> Result<RetryPreview, AppError> {
    let bytes = store.outbox(id, operation)?;
    let mode = store.mode();
    let envelope = read_document(Document::Envelope, &bytes)
        .map_err(|e| outbox_mismatch(mode, "document", e))?;
    if envelope["kind"] == Operation::Request.as_str() {
        let position = requested_slot(&envelope).ok_or_else(|| {
            outbox_mismatch(mode, "slot", Error::Format);
            Malformed::Slot
        })?;
        return Ok(RetryPreview::Request { position });
    }
    // Entrega reservada, comprobada otra vez con la clave del propio expediente.
    let source = store.load_source(id)?;
    let key = read_document(Document::Envelope, &source.retry_export(None)?)?["key"].take();
    // La salida la guardó este almacén: su rechazo no es un aviso.
    let verified =
        verify_stored(&envelope, &key).map_err(|e| outbox_mismatch(mode, "verify", e))?;
    Ok(RetryPreview::Delivery {
        lines: source.private_lines().to_vec(),
        positions: verified.positions(),
    })
}

/// Bytes exactos de una salida reservada, como códigos para la cámara del
/// otro equipo. No escribe ningún archivo ni la marca como escrita.
pub fn reserved_codes(
    store: &dyn CaseStore,
    id: &str,
    operation: &str,
) -> Result<ReservedCodes, AppError> {
    let bytes = store.outbox(id, operation)?;
    let frames = codes::matrices(&bytes)?;
    let kind = read_document(Document::Envelope, &bytes)?["kind"]
        .as_str()
        .and_then(Operation::parse)
        .ok_or(Malformed::Format)?;
    Ok(ReservedCodes {
        kind,
        size: bytes.len(),
        frames,
    })
}
