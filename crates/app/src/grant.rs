//! Ampliación: la fuente revisa una petición y la concede o la deniega; el
//! lector comprueba la ampliación y la incorpora.
use super::{
    LOG_TARGET,
    cases::Outcome,
    error::AppError,
    export::{ExportResult, Output, commit},
    import::Incoming,
    ports::{CaseIndex, Clock, Exchange, SourceStore, ViewerStore},
};
use sealedlines_protocol::{
    Decision, Envelope, Error, ImportResult, SourceCase, SourcePreview, ViewerCase,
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
    store: &dyn SourceStore,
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
fn require_case(store: &dyn CaseIndex, receipt_id: &str) -> Result<(), AppError> {
    if store.contains_case(receipt_id)? {
        return Ok(());
    }
    let error = Error::UnknownReceipt;
    tracing::warn!(
        target: LOG_TARGET,
        event_name = "exchange.case_missing",
        error_code = error.code(),
        "El archivo se refiere a un expediente que este almacén no guarda"
    );
    Err(error.into())
}

/// Lo que ya se sabe que impediría aplicar la decisión sobre una petición
/// revisada: conceder sin confirmar que todo el tramo quedará visible. No
/// cambia nada. Quien va a preguntar a la persona dónde guardar lo comprueba
/// antes; [`grant_request`] lo repite al firmar.
pub fn check_decision(preview: &SourcePreview, decision: Decision) -> Result<(), AppError> {
    match decision {
        Decision::Approve { confirm_all } => Ok(preview.check_consent(confirm_all)?),
        Decision::Deny => Ok(()),
    }
}

/// Deniega una petición ya revisada: solo deja constancia local. Devuelve
/// el expediente con la negativa anotada.
pub fn deny_request(
    ports: &mut Exchange<'_, dyn SourceStore + '_>,
    id: &str,
    preview: SourcePreview,
) -> Result<Outcome<SourceCase, ExportResult>, AppError> {
    let mut source = ports.store.load_source(id)?;
    source.deny(preview, ports.clock.now())?;
    ports.store.save_source(&source, None)?;
    Ok(Outcome {
        case: source,
        result: ExportResult::Denied,
    })
}

/// Concede una petición ya revisada: compromete la ampliación y la saca por
/// el medio elegido. `confirm_all` dice si la persona confirmó que todo el
/// tramo quedará visible.
///
/// Exige el medio: la vista revisada se consume aquí y la petición no se
/// guarda en ningún sitio, así que quien pregunta dónde guardar solo llama
/// cuando ya tiene la respuesta. Si la persona cancela, conserva la vista.
pub fn grant_request(
    ports: &mut Exchange<'_, dyn SourceStore + '_>,
    id: &str,
    preview: SourcePreview,
    confirm_all: bool,
    output: Output<'_>,
) -> Result<Outcome<SourceCase, ExportResult>, AppError> {
    let mut source = ports.store.load_source(id)?;
    let issued = source.approve(preview, confirm_all, ports.clock.now())?;
    commit(ports, source, &issued, output)
}

/// Comprueba una ampliación contra su expediente sin incorporarla. Devuelve
/// el recibo y las posiciones que añadiría.
pub(super) fn check_grant(
    store: &dyn ViewerStore,
    envelope: &Envelope,
    bytes: &[u8],
) -> Result<(String, Vec<u16>), AppError> {
    let declared = envelope.declared()?;
    require_case(store, &declared.receipt_id)?;
    // Candidato desechable: las mismas comprobaciones que la incorporación,
    // sobre una copia que no se guarda.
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

/// Incorpora al expediente del lector una ampliación ya revisada y lo guarda.
/// Que es una ampliación lo decidió quien la abrió; aquí el dominio vuelve a
/// comprobarla entera contra el expediente guardado. Devuelve el expediente
/// como queda.
pub(crate) fn accept_grant(
    store: &mut dyn ViewerStore,
    id: &str,
    bytes: &[u8],
) -> Result<Outcome<ViewerCase, ImportResult>, AppError> {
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
    Ok(Outcome { case, result })
}
