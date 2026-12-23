//! Ampliación: la fuente revisa una petición y la concede o la deniega; el
//! lector comprueba la ampliación y la incorpora.
use super::{
    LOG_TARGET,
    cases::require,
    error::AppError,
    export::{ExportResult, Output, commit},
    import::Incoming,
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

/// Petición de un expediente guardado de la fuente: prepara la vista de lo
/// que quedaría a la vista. Que el archivo es una petición y el almacén el de
/// la fuente lo ha decidido [`crate::import::open_exchange`].
pub(crate) fn preview_request(
    store: &dyn CaseStore,
    clock: &dyn Clock,
    incoming: &Incoming,
) -> Result<RequestPreview, AppError> {
    let receipt_id = incoming.envelope().declared()?.receipt_id;
    require_case(store, &receipt_id)?;
    let source = store.load_source(&receipt_id)?;
    let preview = source.preview_request(incoming.bytes(), clock.now())?;
    Ok(RequestPreview {
        receipt_id,
        source,
        preview,
    })
}

/// Lo que llega se refiere a un expediente de este almacén. Si no está, no
/// falla el almacén: falta la entrega inicial de ese recibo, y eso se dice.
fn require_case(store: &dyn CaseStore, receipt_id: &str) -> Result<(), AppError> {
    if store.contains_case(receipt_id)? {
        return Ok(());
    }
    let error = Error::UnknownReceipt;
    tracing::warn!(
        target: LOG_TARGET,
        event_name = "exchange.case_missing",
        mode = store.mode().name(),
        error_code = error.code(),
        "El archivo se refiere a un expediente que este almacén no guarda"
    );
    Err(error.into())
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
    match (decision, output) {
        (Decision::Deny, _) => {
            let mut source = ports.store.load_source(id)?;
            source.deny(preview, ports.clock.now())?;
            ports.store.save_source(&source, None)?;
            Ok(ExportResult::Denied)
        }
        (Decision::Approve { .. }, None) => Ok(ExportResult::Cancelled),
        (Decision::Approve { confirm_all }, Some(output)) => {
            let mut source = ports.store.load_source(id)?;
            let issued = source.approve(preview, confirm_all, ports.clock.now())?;
            commit(ports, &source, &issued, output)
        }
    }
}

/// Comprueba una ampliación contra su expediente sin incorporarla. Devuelve
/// el recibo y las posiciones que añadiría.
pub(super) fn check_grant(
    store: &dyn CaseStore,
    envelope: &Envelope,
    bytes: &[u8],
) -> Result<(String, Vec<u16>), AppError> {
    let declared = envelope.declared()?;
    // Candidato desechable: las mismas comprobaciones que la incorporación,
    // sobre una copia que no se guarda.
    require_case(store, &declared.receipt_id)?;
    let mut candidate = store.load_viewer(&declared.receipt_id)?;
    let result = candidate.incorporate(bytes)?;
    tracing::debug!(
        target: LOG_TARGET,
        event_name = "delivery.previewed",
        result = result.token(),
        bytes = bytes.len(),
        "Ampliación comprobada para la vista previa; nada guardado"
    );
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
    let result = case.incorporate(bytes)?;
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
