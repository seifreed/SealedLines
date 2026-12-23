//! Peticiones del lector: pedir una posición privada, cancelar o reactivar
//! la petición y cotejar el recibo con la fuente.
use super::{
    cases::require,
    error::AppError,
    export::{ExportResult, Output, fits, publish, resolved},
    operation::{OperationId, Reservation},
    ports::{CaseStore, Exchange, Mode},
};
use sealedlines_protocol::{Comparison, Operation};

/// Crea la petición de `position`, la compromete en el almacén y la saca por
/// el medio elegido. Sin medio, la persona canceló.
pub fn make_request(
    ports: &mut Exchange<'_>,
    id: &str,
    position: u16,
    output: Option<Output<'_>>,
) -> Result<ExportResult, AppError> {
    require(&*ports.store, Mode::Viewer)?;
    let Some(output) = output else {
        return Ok(resolved!("request.make", ExportResult::Cancelled));
    };
    let mut case = ports.store.load_viewer(id)?;
    let bytes = case.make_request(position)?;
    fits(output, bytes.len())?;
    // La petición se reserva con su propio identificador.
    let operation_id = OperationId::of_request(case.request_id(position)?);
    ports.store.save_viewer(
        &case,
        Some(Reservation {
            operation_id: &operation_id,
            kind: Operation::Request,
            bytes: &bytes,
        }),
    )?;
    let result = publish(ports, id, &operation_id, output)?;
    Ok(resolved!("request.make", result))
}

/// Cancela la petición pendiente de `position`: una ampliación ya no la
/// satisface.
pub fn cancel_request(store: &mut dyn CaseStore, id: &str, position: u16) -> Result<(), AppError> {
    let mut case = store.load_viewer(id)?;
    case.cancel_request(position)?;
    store.save_viewer(&case, None)?;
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
    store.save_viewer(&case, None)?;
    Ok(())
}

/// Coteja el recibo del expediente con el identificador que dicta la fuente
/// y guarda el resultado, coincida o no. Devuelve cómo queda el cotejo.
pub fn compare_receipt(
    store: &mut dyn CaseStore,
    id: &str,
    dictated: &str,
) -> Result<Comparison, AppError> {
    let mut case = store.load_viewer(id)?;
    // La discrepancia no es un fallo del caso de uso: es su resultado.
    let _ = case.compare_receipt(dictated);
    store.save_viewer(&case, None)?;
    Ok(case.comparison())
}
