//! Peticiones del lector: pedir una posición privada, cancelar o reactivar
//! la petición y cotejar el recibo con la fuente.
use super::{
    error::AppError,
    export::{ExportResult, Output, fits, publish, resolved},
    ports::{CaseStore, Exchange, Mode},
};

/// Crea la petición de `position`, la compromete en el almacén y la saca por
/// el medio elegido. Sin medio, la persona canceló.
pub fn make_request(
    ports: &mut Exchange<'_>,
    id: &str,
    position: u16,
    output: Option<Output<'_>>,
) -> Result<ExportResult, AppError> {
    ports.store.require(Mode::Viewer)?;
    let Some(output) = output else {
        return Ok(resolved!("request.make", ExportResult::Cancelled));
    };
    let mut case = ports.store.load_viewer(id)?;
    case.make_request(position)?;
    fits(output, case.request_bytes(position)?.len())?;
    let operation = ports.store.reserve_request(&case, position)?;
    let result = publish(ports, id, &operation, output)?;
    Ok(resolved!("request.make", result))
}

/// Cancela la petición pendiente de `position`: una ampliación ya no la
/// satisface.
pub fn cancel_request(store: &mut dyn CaseStore, id: &str, position: u16) -> Result<(), AppError> {
    let mut case = store.load_viewer(id)?;
    case.cancel_request(position)?;
    store.save_viewer(&case)?;
    Ok(())
}

/// Vuelve a activar una petición cancelada.
pub fn reactivate_request(
    store: &mut dyn CaseStore,
    id: &str,
    position: u16,
) -> Result<(), AppError> {
    let mut case = store.load_viewer(id)?;
    case.reactivate_request(position)?;
    store.save_viewer(&case)?;
    Ok(())
}

/// Coteja el recibo del expediente con el identificador que dicta la fuente
/// y guarda el resultado, coincida o no. Devuelve si coincide.
pub fn compare_receipt(
    store: &mut dyn CaseStore,
    id: &str,
    dictated: &str,
) -> Result<bool, AppError> {
    let mut case = store.load_viewer(id)?;
    let matched = case.compare_receipt(dictated).is_ok();
    store.save_viewer(&case)?;
    Ok(matched)
}
