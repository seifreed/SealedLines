//! Peticiones del lector: pedir una posición privada, cancelar o reactivar
//! la petición y cotejar el recibo con la fuente.
use super::{
    error::AppError,
    export::{ExportResult, Output, Reserved, publish},
    operation::{OperationId, Reservation},
    ports::{Exchange, ViewerStore},
};
use sealedlines_protocol::{Comparison, Operation};

/// La petición de `position` se aceptaría ahora: la posición existe, sigue
/// privada, no se canceló su petición y el cotejo no discrepa. No cambia
/// nada. Quien va a preguntar a la persona dónde guardar lo comprueba antes;
/// [`make_request`] lo repite al crearla.
pub fn check_request(store: &dyn ViewerStore, id: &str, position: u16) -> Result<(), AppError> {
    Ok(store.load_viewer(id)?.check_request(position)?)
}

/// Crea la petición de `position`, la compromete en el almacén y la saca por
/// el medio elegido.
pub fn make_request(
    ports: &mut Exchange<'_, dyn ViewerStore + '_>,
    id: &str,
    position: u16,
    output: Output<'_>,
) -> Result<ExportResult, AppError> {
    let mut case = ports.store.load_viewer(id)?;
    let bytes = case.make_request(position, ports.entropy)?;
    // La petición se reserva con su propio identificador. Repetirla es
    // reservar otra vez la misma salida, y el almacén conserva la que ya
    // tenía, con su anotación de escrita: por eso no se consulta antes.
    let operation_id = OperationId::of_request(case.request_id(position)?);
    ports.store.save_viewer(
        &case,
        Some(Reservation {
            operation_id: &operation_id,
            kind: Operation::Request,
            bytes: &bytes,
        }),
    )?;
    let reserved = Reserved {
        receipt_id: id,
        operation_id: &operation_id,
        bytes: &bytes,
    };
    Ok(publish(ports.store, ports.files, &reserved, output))
}

/// Cancela la petición pendiente de `position`: una ampliación ya no la
/// satisface.
pub fn cancel_request(
    store: &mut dyn ViewerStore,
    id: &str,
    position: u16,
) -> Result<(), AppError> {
    let mut case = store.load_viewer(id)?;
    case.cancel_request(position)?;
    store.save_viewer(&case, None)?;
    Ok(())
}

/// Vuelve a activar una petición cancelada.
pub fn reactivate_request(
    store: &mut dyn ViewerStore,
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
    store: &mut dyn ViewerStore,
    id: &str,
    dictated: &str,
) -> Result<Comparison, AppError> {
    let mut case = store.load_viewer(id)?;
    let comparison = case.compare_receipt(dictated);
    store.save_viewer(&case, None)?;
    Ok(comparison)
}
