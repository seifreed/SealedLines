//! Ampliación: la fuente revisa una petición y la concede o la deniega; el
//! lector comprueba la ampliación y la incorpora.
use super::{
    LOG_TARGET,
    cases::require,
    error::AppError,
    export::{ExportResult, Output, fits, publish, resolved},
    import::Incoming,
    operation::{OperationId, Reservation},
    ports::{CaseStore, Clock, Exchange, Mode},
};
use sealedlines_protocol::{
    Decision, Envelope, Error, ImportResult, Operation, SourceCase, SourcePreview,
};

/// Petición abierta en el modo fuente, a la espera de la decisión.
pub struct RequestPreview {
    /// Recibo del expediente al que se dirige.
    pub receipt_id: String,
    /// Expediente de la fuente, tal como está guardado.
    pub source: SourceCase,
    /// Vista de lo que quedaría a la vista si se concede.
    pub preview: SourcePreview,
}

/// Archivo de intercambio abierto en modo fuente: solo vale una petición de
/// un expediente guardado. Prepara la vista de lo que quedaría a la vista.
pub fn preview_request(
    store: &dyn CaseStore,
    clock: &dyn Clock,
    incoming: &Incoming,
) -> Result<RequestPreview, AppError> {
    if incoming.kind() != Operation::Request {
        return Err(AppError::ExchangeKind(Mode::Source));
    }
    let receipt_id = incoming.envelope().declared()?.receipt_id;
    let source = store.load_source(&receipt_id)?;
    let preview = source.preview_request(incoming.bytes(), clock.now())?;
    Ok(RequestPreview {
        receipt_id,
        source,
        preview,
    })
}

/// Decide una petición ya revisada. Denegarla solo deja constancia local;
/// concederla compromete la ampliación y la saca por el medio elegido. Sin
/// medio para una concesión, la persona canceló.
pub fn decide_request(
    ports: &mut Exchange<'_>,
    id: &str,
    preview: SourcePreview,
    decision: Decision,
    output: Option<Output<'_>>,
) -> Result<ExportResult, AppError> {
    require(&*ports.store, Mode::Source)?;
    if decision != Decision::Deny && output.is_none() {
        return Ok(resolved!("delivery.decision", ExportResult::Cancelled));
    }
    let mut source = ports.store.load_source(id)?;
    let Some(issued) = source.decide(preview, decision, ports.clock.now())? else {
        ports.store.save_source(&source, None)?;
        return Ok(resolved!("delivery.decision", ExportResult::Denied));
    };
    let output = output.ok_or(AppError::Input)?;
    fits(output, issued.bytes.len())?;
    // La ampliación lleva el identificador de la petición a la que responde.
    let request_id = issued.request_id.as_deref().ok_or(Error::Format)?;
    let operation_id = OperationId::of_request(request_id);
    ports.store.save_source(
        &source,
        Some(Reservation {
            operation_id: &operation_id,
            kind: Operation::Grant,
            bytes: &issued.bytes,
        }),
    )?;
    let result = publish(ports, id, &operation_id, output)?;
    Ok(resolved!("delivery.decision", result))
}

/// Comprueba una ampliación contra su expediente sin incorporarla. Devuelve
/// el recibo y las posiciones que añadiría.
pub(super) fn check_grant(
    store: &dyn CaseStore,
    envelope: &Envelope,
    bytes: &[u8],
) -> Result<(String, Vec<u16>), AppError> {
    let declared = envelope.declared()?;
    let mut candidate = store.load_viewer(&declared.receipt_id)?;
    // Candidato desechable: mismas comprobaciones, sin anunciar una
    // incorporación que no se guarda.
    candidate.preview_delivery(bytes)?;
    Ok((declared.receipt_id, declared.positions))
}

/// Incorpora una ampliación al expediente del lector y lo guarda.
pub(crate) fn accept_grant(
    store: &mut dyn CaseStore,
    id: &str,
    bytes: &[u8],
) -> Result<ImportResult, AppError> {
    require(&*store, Mode::Viewer)?;
    if Envelope::read(bytes)?.kind() != Operation::Grant {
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
    store.save_viewer(&case, None)?;
    tracing::debug!(
        target: LOG_TARGET,
        event_name = "delivery.accept_grant",
        result = result.token(),
        bytes = bytes.len(),
        "Ampliación incorporada y guardada"
    );
    Ok(result)
}
