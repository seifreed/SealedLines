//! Ampliación: la fuente revisa una petición y la concede o la deniega; el
//! lector comprueba la ampliación y la incorpora.
use super::{
    LOG_TARGET,
    error::{AppError, Malformed},
    export::{ExportResult, Output, fits, publish, resolved},
    import::Incoming,
    initial::import_token,
    ports::{CaseStore, Clock, Exchange, Mode},
};
use sealedlines_protocol::{
    Document, Error, ImportResult, Operation, SourceCase, SourcePreview, read_compact,
    read_document,
};
use serde_json::Value;

/// Petición abierta en el modo fuente, a la espera de la decisión.
pub struct RequestPreview {
    pub receipt_id: String,
    pub source: SourceCase,
    pub preview: SourcePreview,
}

/// Contenido firmado de la entrega que viaja dentro de un sobre.
pub(super) fn delivery_payload(envelope: &Value) -> Result<Value, AppError> {
    let delivery = envelope["delivery"].as_str().ok_or(Malformed::Delivery)?;
    let (_, payload) = read_compact(delivery)?;
    Ok(read_document(Document::Delivery, &payload)?)
}

/// Posiciones que una ampliación añade. El esquema ya las acotó; lo que no
/// quepa queda como 0, que no es una posición.
pub(super) fn granted_positions(payload: &Value) -> Result<Vec<u16>, AppError> {
    Ok(payload["slots"]
        .as_array()
        .ok_or(Malformed::Positions)?
        .iter()
        .map(|slot| {
            slot.as_u64()
                .and_then(|slot| u16::try_from(slot).ok())
                .unwrap_or(0)
        })
        .collect())
}

/// Archivo de intercambio abierto en modo fuente: solo vale una petición de
/// un expediente guardado. Prepara la vista de lo que quedaría a la vista.
pub fn preview_request(
    store: &dyn CaseStore,
    clock: &dyn Clock,
    incoming: &Incoming,
) -> Result<RequestPreview, AppError> {
    if incoming.kind() != Some(Operation::Request) {
        return Err(AppError::ExchangeKind(Mode::Source));
    }
    let receipt_id = incoming.envelope()["receiptId"]
        .as_str()
        .ok_or(Malformed::Reference)?
        .to_owned();
    let source = store.load_source(&receipt_id)?;
    let preview = source.preview_request_at(incoming.bytes(), clock.now())?;
    Ok(RequestPreview {
        receipt_id,
        source,
        preview,
    })
}

/// Decide una petición ya revisada. Denegarla solo deja constancia local;
/// concederla compromete la ampliación y la saca por el medio elegido.
pub fn decide_request(
    ports: &mut Exchange<'_>,
    id: &str,
    preview: SourcePreview,
    approve: bool,
    output: Option<Output<'_>>,
    confirm_all: bool,
) -> Result<ExportResult, AppError> {
    ports.store.require(Mode::Source)?;
    if approve && output.is_none() {
        return Ok(resolved!("delivery.decision", ExportResult::Cancelled));
    }
    let mut source = ports.store.load_source(id)?;
    let bytes = source.decide_at(preview, approve, confirm_all, ports.clock.now())?;
    let Some(bytes) = bytes else {
        ports.store.save_source(&source)?;
        return Ok(resolved!("delivery.decision", ExportResult::Denied));
    };
    let output = output.ok_or(AppError::Input)?;
    fits(output, bytes.len())?;
    let envelope = read_document(Document::Envelope, &bytes)?;
    let (_, payload) = read_compact(envelope["delivery"].as_str().ok_or(Error::Format)?)?;
    let payload = read_document(Document::Delivery, &payload)?;
    let request = payload["requestId"].as_str().ok_or(Error::Format)?;
    let operation = ports.store.reserve_source(&source, Some(request))?;
    let result = publish(ports, id, &operation, output)?;
    Ok(resolved!("delivery.decision", result))
}

/// Comprueba una ampliación contra su expediente sin incorporarla. Devuelve
/// el recibo y las posiciones que añadiría.
pub(super) fn check_grant(
    store: &dyn CaseStore,
    envelope: &Value,
    bytes: &[u8],
) -> Result<(String, Vec<u16>), AppError> {
    let payload = delivery_payload(envelope)?;
    let id = payload["receiptId"]
        .as_str()
        .ok_or(Malformed::Reference)?
        .to_owned();
    let mut candidate = store.load_viewer(&id)?;
    // Candidato desechable: mismas comprobaciones, sin anunciar una
    // incorporación que no se guarda.
    candidate.preview_delivery(bytes)?;
    let positions = granted_positions(&payload)?;
    Ok((id, positions))
}

/// Incorpora una ampliación al expediente del lector y lo guarda.
pub fn accept_grant(
    store: &mut dyn CaseStore,
    id: &str,
    bytes: &[u8],
) -> Result<ImportResult, AppError> {
    store.require(Mode::Viewer)?;
    if read_document(Document::Envelope, bytes)?["kind"] != Operation::Grant.as_str() {
        tracing::warn!(
            target: LOG_TARGET,
            event_name = "delivery.rejected",
            reason = "kind",
            error_code = Error::Format.code(),
            "El archivo no es una ampliación"
        );
        return Err(Error::Format.into());
    }
    let mut case = store.load_viewer(id)?;
    let result = case.incorporate_unsaved(bytes)?;
    store.save_viewer(&case)?;
    tracing::debug!(
        target: LOG_TARGET,
        event_name = "delivery.accept_grant",
        result = import_token(result),
        bytes = bytes.len(),
        "Ampliación incorporada y guardada"
    );
    Ok(result)
}
