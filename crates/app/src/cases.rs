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
    let has_next = !store.list_cases(page.saturating_add(1))?.is_empty();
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

/// Expediente ya restaurado, del modo que sea. Lo entrega el almacén al
/// cargarlo o el caso de uso que lo acaba de guardar: quien lo enseña
/// después no lo carga otra vez.
pub enum AnyCase {
    /// El de la fuente, con la clave de emisión.
    Source(Box<SourceCase>),
    /// El del lector.
    Viewer(Box<ViewerCase>),
}
impl From<SourceCase> for AnyCase {
    fn from(case: SourceCase) -> Self {
        Self::Source(Box::new(case))
    }
}
impl From<ViewerCase> for AnyCase {
    fn from(case: ViewerCase) -> Self {
        Self::Viewer(Box::new(case))
    }
}

/// Lo que deja un caso de uso que guarda un expediente: su resultado y el
/// expediente tal como quedó guardado. Cada acción restaura el expediente
/// una sola vez, con toda su verificación, y trabaja con esa copia hasta
/// enseñarla.
pub struct Outcome<C, R> {
    /// El expediente, con el cambio ya guardado.
    pub case: C,
    /// Lo que el caso de uso resuelve.
    pub result: R,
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
    let case = match store {
        AnyStore::Source(store) => store.load_source(id)?.into(),
        AnyStore::Viewer(store) => store.load_viewer(id)?.into(),
    };
    Ok(with_outputs(case, outputs))
}

/// Un expediente que esta misma acción ya restauró, o acaba de guardar, con
/// las salidas que el almacén le tiene reservadas ahora. Es lo mismo que
/// entrega [`open_case`], sin cargarlo ni verificarlo otra vez.
pub fn opened(index: &dyn CaseIndex, case: AnyCase) -> Result<OpenedCase, AppError> {
    let id = match &case {
        AnyCase::Source(case) => case.receipt_id(),
        AnyCase::Viewer(case) => case.receipt_id(),
    };
    let outputs = index.outputs(id)?;
    Ok(with_outputs(case, outputs))
}

/// El expediente con lo que se puede hacer con cada una de sus salidas.
fn with_outputs(case: AnyCase, outputs: Vec<ReservedOutput>) -> OpenedCase {
    match case {
        AnyCase::Source(case) => {
            let outputs = offered(Loaded::Source(&case), outputs);
            OpenedCase::Source { case, outputs }
        }
        AnyCase::Viewer(case) => {
            let outputs = offered(Loaded::Viewer(&case), outputs);
            OpenedCase::Viewer { case, outputs }
        }
    }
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
