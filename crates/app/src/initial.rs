//! Entrega inicial: la fuente la revisa y la emite; el lector la acepta.
use super::{
    LOG_TARGET,
    cases::require,
    error::AppError,
    export::{ExportResult, Output, fits, publish, resolved},
    operation::{OperationId, Reservation},
    ports::{CaseStore, Clock, Exchange, Mode},
};
use sealedlines_protocol::{
    Decision, Error, FrozenLine, ImportResult, Operation, SourceCase, SourcePreview, ViewerCase,
    verify_initial,
};

/// Firma el recibo de un borrador y prepara la vista de lo que verá el
/// destinatario si se entregan los mensajes `chosen`, numerados como en el
/// borrador (desde 1). Nada se guarda todavía.
///
/// Todo expediente nuevo se emite en el formato v2 (decisión 0025): el
/// recibo se rellena hasta un tamaño fijo y el tramo empieza en una posición
/// aleatoria, así que el número de cada mensaje en el borrador se traduce
/// aquí a su posición en el recibo recién firmado.
pub fn preview_initial(
    clock: &dyn Clock,
    draft: Vec<FrozenLine>,
    label: String,
    chosen: &[u16],
) -> Result<(SourceCase, SourcePreview), Error> {
    let source = SourceCase::new_v2(draft, label)?;
    let slots: Vec<u16> = chosen
        .iter()
        .map(|ordinal| source.position_of(*ordinal))
        .collect();
    let preview = source.preview_initial(&slots, clock.now())?;
    Ok((source, preview))
}

/// Emite la entrega inicial revisada: la compromete en el almacén y después
/// la saca por el medio elegido. Sin medio, la persona canceló.
/// `confirm_all` dice si confirmó que todo el tramo quedará visible.
pub fn commit_initial(
    ports: &mut Exchange<'_>,
    mut source: SourceCase,
    preview: SourcePreview,
    output: Option<Output<'_>>,
    confirm_all: bool,
) -> Result<ExportResult, AppError> {
    require(&*ports.store, Mode::Source)?;
    let Some(output) = output else {
        return Ok(resolved!("delivery.initial", ExportResult::Cancelled));
    };
    let issued = source
        .decide(
            preview,
            Decision::Approve { confirm_all },
            ports.clock.now(),
        )?
        .ok_or(Error::Internal)?;
    fits(output, issued.bytes.len())?;
    // La entrega inicial no responde a ninguna petición: su salida lleva el
    // nombre de la propia operación.
    let operation_id = OperationId::initial();
    ports.store.save_source(
        &source,
        Some(Reservation {
            operation_id: &operation_id,
            kind: Operation::Initial,
            bytes: &issued.bytes,
        }),
    )?;
    let result = publish(ports, source.receipt_id(), &operation_id, output)?;
    Ok(resolved!("delivery.initial", result))
}

/// Entrega inicial incorporada al almacén del lector.
pub(crate) struct AcceptedInitial {
    /// Recibo del expediente que abre.
    pub(crate) receipt_id: String,
    /// Si abrió el expediente o ya estaba incorporada.
    pub(crate) result: ImportResult,
}

/// Incorpora una entrega inicial al almacén del lector: abre el expediente
/// o, si ya existe, comprueba que es la misma entrega.
pub(crate) fn accept_initial(
    store: &mut dyn CaseStore,
    bytes: &[u8],
) -> Result<AcceptedInitial, AppError> {
    require(&*store, Mode::Viewer)?;
    let verified = verify_initial(bytes)?;
    let receipt_id = verified.receipt_id().to_owned();
    let (case, result) = if store.contains_case(&receipt_id)? {
        let mut case = store.load_viewer(&receipt_id)?;
        let result = case.incorporate_unsaved(bytes)?;
        (case, result)
    } else {
        (ViewerCase::open(verified)?, ImportResult::Applied)
    };
    store.save_viewer(&case, None)?;
    // El controlador anuncia la entrega aceptada; aquí solo queda el detalle.
    tracing::debug!(
        target: LOG_TARGET,
        event_name = "delivery.accept_initial",
        result = result.token(),
        bytes = bytes.len(),
        "Entrega inicial incorporada y guardada"
    );
    Ok(AcceptedInitial { receipt_id, result })
}
