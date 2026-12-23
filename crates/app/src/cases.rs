//! Expedientes del almacén abierto: listarlos por páginas, abrir uno y
//! borrarlo.
use super::{
    LOG_TARGET,
    error::{AppError, Confirmation, VaultError},
    operation::ReservedOutput,
    ports::{CaseStore, Mode},
};
use sealedlines_protocol::{Error, FrozenLine, SourceCase, ViewerCase};

/// El caso de uso pertenece a un modo: falla si el almacén es del otro.
pub(crate) fn require(store: &dyn CaseStore, mode: Mode) -> Result<(), AppError> {
    if store.mode() == mode {
        return Ok(());
    }
    let error = VaultError::Mode;
    tracing::warn!(
        target: LOG_TARGET,
        event_name = "vault.mode_mismatch",
        mode = store.mode().name(),
        error_code = error.code(),
        "La operación pertenece al otro modo del almacén"
    );
    Err(error.into())
}

/// Un expediente en la lista.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CaseEntry {
    /// Identificador de su recibo.
    pub id: String,
    /// Etiqueta del destinatario. Solo la fuente la tiene: el lector no
    /// conoce ningún nombre.
    pub label: Option<String>,
}

/// Una página de la lista de expedientes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CasePage {
    /// Expedientes de la página.
    pub entries: Vec<CaseEntry>,
    /// Hay al menos un expediente más detrás de esta página.
    pub has_next: bool,
}

/// Página `page` de la lista de expedientes del almacén.
pub fn list_page(store: &dyn CaseStore, page: usize) -> Result<CasePage, AppError> {
    let ids = store.list_cases(page)?;
    // Hay otra página si la siguiente consulta, la misma que la servirá,
    // devuelve algo.
    let has_next = !ids.is_empty() && !store.list_cases(page.saturating_add(1))?.is_empty();
    let mut entries = Vec::with_capacity(ids.len());
    for id in ids {
        let label = match store.mode() {
            Mode::Source => Some(store.load_source(&id)?.recipient_label().to_owned()),
            Mode::Viewer => None,
        };
        entries.push(CaseEntry { id, label });
    }
    Ok(CasePage { entries, has_next })
}

/// Expediente cargado, con sus salidas reservadas.
pub enum OpenedCase {
    /// El de la fuente, con la clave de emisión.
    Source {
        /// Expediente restaurado.
        case: Box<SourceCase>,
        /// Entregas reservadas.
        outputs: Vec<ReservedOutput>,
    },
    /// El del lector.
    Viewer {
        /// Expediente restaurado.
        case: Box<ViewerCase>,
        /// Peticiones reservadas.
        outputs: Vec<ReservedOutput>,
    },
}

/// Carga el expediente `id` del almacén, del modo que este sea.
pub fn open_case(store: &dyn CaseStore, id: &str) -> Result<OpenedCase, AppError> {
    let outputs = store.outputs(id)?;
    Ok(match store.mode() {
        Mode::Source => OpenedCase::Source {
            case: Box::new(store.load_source(id)?),
            outputs,
        },
        Mode::Viewer => OpenedCase::Viewer {
            case: Box::new(store.load_viewer(id)?),
            outputs,
        },
    })
}

/// Borra el expediente `id` solo de este almacén. Sin la confirmación
/// expresa no borra nada.
pub fn delete_case(store: &mut dyn CaseStore, id: &str, confirmed: bool) -> Result<(), AppError> {
    if !confirmed {
        tracing::warn!(
            target: LOG_TARGET,
            event_name = "case.delete_refused",
            confirmed,
            error_code = VaultError::Write.code(),
            "Borrado de caso sin confirmación: no se ha borrado nada"
        );
        return Err(AppError::Unconfirmed(Confirmation::DeleteCase));
    }
    Ok(store.delete_case(id)?)
}

/// Tramo completo de un expediente de la fuente, para ofrecerlo a otro
/// destinatario. No sale del equipo.
pub fn source_lines(store: &dyn CaseStore, id: &str) -> Result<Vec<FrozenLine>, AppError> {
    Ok(store.load_source(id)?.private_lines().to_vec())
}

/// El expediente `id` del lector admite peticiones y ampliaciones: su cotejo
/// no discrepa. Es la regla que proyecta `can_exchange`.
pub fn check_exchange(store: &dyn CaseStore, id: &str) -> Result<(), AppError> {
    if store.load_viewer(id)?.can_exchange() {
        Ok(())
    } else {
        Err(Error::CompareMismatch.into())
    }
}
