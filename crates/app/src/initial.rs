//! Entrega inicial: la fuente la revisa y la emite; el lector la acepta.
use super::{
    LOG_TARGET,
    error::AppError,
    export::{ExportResult, Output, fits, publish, resolved},
    ports::{CaseStore, Clock, Exchange, Mode},
};
use sealedlines_protocol::{
    Error, FrozenLine, ImportResult, SourceCase, SourcePreview, ViewerCase, verify_initial,
};

/// Resultado como etiqueta fija para el registro.
pub(super) fn import_token(result: ImportResult) -> &'static str {
    match result {
        ImportResult::Applied => "applied",
        ImportResult::AlreadyApplied => "already_applied",
    }
}

/// Firma el recibo de un borrador y prepara la vista de lo que verá el
/// destinatario si se entregan `slots`. Nada se guarda todavía.
pub fn preview_initial(
    clock: &dyn Clock,
    draft: Vec<FrozenLine>,
    label: String,
    slots: &[u16],
) -> Result<(SourceCase, SourcePreview), Error> {
    let source = SourceCase::new(draft, label)?;
    let preview = source.preview_initial_at(slots, clock.now())?;
    Ok((source, preview))
}

/// Emite la entrega inicial revisada: la compromete en el almacén y después
/// la saca por el medio elegido. Sin medio, la persona canceló.
pub fn commit_initial(
    ports: &mut Exchange<'_>,
    mut source: SourceCase,
    preview: SourcePreview,
    output: Option<Output<'_>>,
    confirm_all: bool,
) -> Result<ExportResult, AppError> {
    ports.store.require(Mode::Source)?;
    let Some(output) = output else {
        return Ok(resolved!("delivery.initial", ExportResult::Cancelled));
    };
    let bytes = source
        .decide_at(preview, true, confirm_all, ports.clock.now())?
        .ok_or(Error::Profile)?;
    fits(output, bytes.len())?;
    let operation = ports.store.reserve_source(&source, None)?;
    let result = publish(ports, source.receipt_id(), &operation, output)?;
    Ok(resolved!("delivery.initial", result))
}

/// Incorpora una entrega inicial al almacén del lector. Devuelve el recibo.
pub fn accept_initial(store: &mut dyn CaseStore, bytes: &[u8]) -> Result<String, AppError> {
    store.require(Mode::Viewer)?;
    let verified = verify_initial(bytes)?;
    let id = verified.receipt_id().to_owned();
    let (case, result) = if store.contains_case(&id)? {
        let mut case = store.load_viewer(&id)?;
        let result = case.incorporate_unsaved(bytes)?;
        (case, result)
    } else {
        (ViewerCase::open(verified)?, ImportResult::Applied)
    };
    store.save_viewer(&case)?;
    // El controlador anuncia la entrega aceptada; aquí solo queda el detalle.
    tracing::debug!(
        target: LOG_TARGET,
        event_name = "delivery.accept_initial",
        result = import_token(result),
        bytes = bytes.len(),
        "Entrega inicial incorporada y guardada"
    );
    Ok(id)
}
