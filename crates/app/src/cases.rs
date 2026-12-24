//! Expedientes del almacén abierto: listarlos por páginas, abrir uno y
//! borrarlo.
pub use super::ports::CaseEntry;
use super::{
    LOG_TARGET,
    error::{AppError, CONFIRMATION_CODE, Confirmation},
    operation::ReservedOutput,
    ports::{AnyStore, CaseIndex, SourceStore, ViewerStore},
    retry::{self, Loaded},
};
use sealedlines_protocol::{Error, FrozenLine, SourceCase, ViewerCase};

/// Una página de la lista de expedientes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CasePage {
    /// Expedientes de la página.
    pub entries: Vec<CaseEntry>,
    /// Hay al menos un expediente más detrás de esta página.
    pub has_next: bool,
}

/// Página `page` de la lista de expedientes del almacén. Listar no abre
/// ningún expediente: el almacén entrega el recibo y la etiqueta de cada uno.
pub fn list_page(store: &dyn CaseIndex, page: usize) -> Result<CasePage, AppError> {
    let entries = store.list_cases(page)?;
    // Hay otra página si la siguiente consulta, la misma que la servirá,
    // devuelve algo.
    let has_next = !entries.is_empty() && !store.list_cases(page.saturating_add(1))?.is_empty();
    Ok(CasePage { entries, has_next })
}

/// Salida reservada de un expediente abierto, con lo que se puede hacer con
/// ella ahora.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OfferedOutput {
    /// La salida, tal como consta en el almacén.
    pub reserved: ReservedOutput,
    /// El expediente volvería a emitirla: [`retry::preview_retry`] y
    /// [`retry::retry_export`] aplican esta misma regla.
    pub retryable: bool,
}

/// Expediente cargado, con sus salidas reservadas.
pub enum OpenedCase {
    /// El de la fuente, con la clave de emisión.
    Source {
        /// Expediente restaurado.
        case: Box<SourceCase>,
        /// Entregas reservadas.
        outputs: Vec<OfferedOutput>,
    },
    /// El del lector.
    Viewer {
        /// Expediente restaurado.
        case: Box<ViewerCase>,
        /// Peticiones reservadas.
        outputs: Vec<OfferedOutput>,
    },
}

/// Cada salida reservada con lo que el expediente permite hacer con ella.
fn offered(case: Loaded<'_>, outputs: Vec<ReservedOutput>) -> Vec<OfferedOutput> {
    outputs
        .into_iter()
        .map(|reserved| OfferedOutput {
            retryable: retry::reissued(case, &reserved.operation_id).is_ok(),
            reserved,
        })
        .collect()
}

/// Carga el expediente `id` del almacén, del modo que este sea.
pub fn open_case(store: &AnyStore<'_>, id: &str) -> Result<OpenedCase, AppError> {
    let outputs = store.index().outputs(id)?;
    Ok(match store {
        AnyStore::Source(store) => {
            let case = Box::new(store.load_source(id)?);
            let outputs = offered(Loaded::Source(&case), outputs);
            OpenedCase::Source { case, outputs }
        }
        AnyStore::Viewer(store) => {
            let case = Box::new(store.load_viewer(id)?);
            let outputs = offered(Loaded::Viewer(&case), outputs);
            OpenedCase::Viewer { case, outputs }
        }
    })
}

/// Borra el expediente `id` solo de este almacén. Sin la confirmación
/// expresa no borra nada.
pub fn delete_case(store: &mut dyn CaseIndex, id: &str, confirmed: bool) -> Result<(), AppError> {
    if !confirmed {
        tracing::warn!(
            target: LOG_TARGET,
            event_name = "case.delete_refused",
            confirmed,
            error_code = CONFIRMATION_CODE,
            "Borrado de caso sin confirmación: no se ha borrado nada"
        );
        return Err(AppError::Unconfirmed(Confirmation::DeleteCase));
    }
    Ok(store.delete_case(id)?)
}

/// Tramo completo de un expediente de la fuente, para ofrecerlo a otro
/// destinatario. No sale del equipo.
pub fn source_lines(store: &dyn SourceStore, id: &str) -> Result<Vec<FrozenLine>, AppError> {
    Ok(store.load_source(id)?.private_lines().to_vec())
}

/// El expediente `id` del lector admite peticiones y ampliaciones: su cotejo
/// no discrepa. Es la regla que proyecta `can_exchange`.
pub fn check_exchange(store: &dyn ViewerStore, id: &str) -> Result<(), AppError> {
    if store.load_viewer(id)?.can_exchange() {
        Ok(())
    } else {
        Err(Error::CompareMismatch.into())
    }
}
