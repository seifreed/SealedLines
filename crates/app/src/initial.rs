//! Entrega inicial: la fuente la revisa y la emite; el lector la acepta.
use super::{
    LOG_TARGET,
    cases::Outcome,
    drafting::Drafting,
    error::AppError,
    export::{ExportResult, Output, commit},
    ports::{Clock, Exchange, SourceStore, ViewerStore},
};
use sealedlines_protocol::{
    Envelope, Error, FrozenLine, ImportResult, SourceCase, SourcePreview, ViewerCase,
    verify_initial_envelope,
};

/// Firma el recibo de un borrador y prepara la vista de lo que verá el
/// destinatario si se entregan los mensajes `chosen`, numerados como en el
/// borrador (desde 1). Nada se guarda todavía.
///
/// La etiqueta del destinatario no puede ser la de otro expediente del
/// almacén: se comprueba aquí, antes de firmar el recibo y de enseñar nada,
/// para que la persona la corrija sobre el borrador.
///
/// Todo expediente nuevo se emite en el formato v2 (decisión 0025): el
/// recibo se rellena hasta un tamaño fijo y el tramo empieza en una posición
/// aleatoria, así que el número de cada mensaje en el borrador se traduce
/// aquí a su posición en el recibo recién firmado.
pub fn preview_initial(
    ports: &mut Exchange<'_, dyn SourceStore + '_>,
    draft: Vec<FrozenLine>,
    label: String,
    chosen: &[u16],
) -> Result<(SourceCase, SourcePreview), AppError> {
    require_free_label(&*ports.store, &label)?;
    let source = SourceCase::new_v2(draft, label, ports.entropy)?;
    let preview = preview_chosen(&source, ports.clock, chosen)?;
    Ok((source, preview))
}

/// Vista de entregar los mensajes `chosen` de un recibo ya firmado: traduce
/// el número de cada mensaje en el borrador a su posición en el recibo, esté
/// donde esté el tramo.
pub(crate) fn preview_chosen(
    source: &SourceCase,
    clock: &dyn Clock,
    chosen: &[u16],
) -> Result<SourcePreview, Error> {
    let slots: Vec<u16> = chosen
        .iter()
        .map(|ordinal| source.position_of(*ordinal))
        .collect();
    source.preview_initial(&slots, clock.now())
}

/// Lo que ya se sabe que impediría emitir una entrega inicial revisada: la
/// etiqueta la lleva otro expediente, o falta confirmar que todo el tramo
/// quedará visible. No cambia nada. Quien va a preguntar a la persona dónde
/// guardar lo comprueba antes; [`commit_initial`] lo repite al emitir.
pub fn check_initial(
    store: &dyn SourceStore,
    source: &SourceCase,
    preview: &SourcePreview,
    confirm_all: bool,
) -> Result<(), AppError> {
    require_free_label(store, source.recipient_label())?;
    Ok(preview.check_consent(confirm_all)?)
}

/// Emite la entrega inicial revisada: la compromete en el almacén y después
/// la saca por el medio elegido. Repite [`check_initial`] antes de anotar
/// nada en el expediente: el almacén pudo cambiar desde que se enseñó la
/// vista.
/// `confirm_all` dice si confirmó que todo el tramo quedará visible.
/// Comprometida la entrega, el borrador del que salió queda emitido: aunque
/// el archivo no llegue a constar, el expediente ya existe y la salida se
/// repite desde él. Devuelve ese expediente, ya guardado.
pub fn commit_initial(
    ports: &mut Exchange<'_, dyn SourceStore + '_>,
    drafting: &mut Drafting,
    mut source: SourceCase,
    preview: SourcePreview,
    output: Output<'_>,
    confirm_all: bool,
) -> Result<Outcome<SourceCase, ExportResult>, AppError> {
    check_initial(&*ports.store, &source, &preview, confirm_all)?;
    let issued = source.approve(preview, confirm_all, ports.clock.now())?;
    let committed = commit(ports, source, &issued, output)?;
    drafting.emitted();
    Ok(committed)
}

/// Cada destinatario lleva una etiqueta distinta en el almacén de la fuente:
/// es lo que la persona ve para distinguir sus expedientes. Se comprueba al
/// pedir la vista, antes de firmar el recibo, y otra vez al emitir, antes de
/// guardar el expediente.
fn require_free_label(store: &dyn SourceStore, label: &str) -> Result<(), AppError> {
    if !store.label_in_use(label)? {
        return Ok(());
    }
    tracing::warn!(
        target: LOG_TARGET,
        event_name = "issuance.label_taken",
        "Ya hay un expediente con esa etiqueta; no se ha guardado nada"
    );
    Err(AppError::LabelTaken)
}

/// Incorpora una entrega inicial al almacén del lector: abre el expediente
/// o, si ya existe, comprueba que es la misma entrega. Dice si lo abrió o ya
/// estaba incorporada, y devuelve el expediente como queda. La entrega se
/// verifica una vez: el expediente que ya existe dice si es la suya sin
/// verificarla de nuevo.
pub(crate) fn accept_initial(
    store: &mut dyn ViewerStore,
    envelope: &Envelope,
) -> Result<Outcome<ViewerCase, ImportResult>, AppError> {
    let verified = verify_initial_envelope(envelope)?;
    let (case, result) = if store.contains_case(verified.receipt_id())? {
        let case = store.load_viewer(verified.receipt_id())?;
        case.holds_initial(&verified)?;
        (case, ImportResult::AlreadyApplied)
    } else {
        (ViewerCase::open(verified), ImportResult::Applied)
    };
    store.save_viewer(&case, None)?;
    // El controlador anuncia la entrega aceptada; aquí solo queda el detalle.
    tracing::debug!(
        target: LOG_TARGET,
        event_name = "delivery.accept_initial",
        result = result.token(),
        bytes = envelope.bytes().len(),
        "Entrega inicial incorporada y guardada"
    );
    Ok(Outcome { case, result })
}
