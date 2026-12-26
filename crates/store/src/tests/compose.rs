//! Los casos de uso de `app` compuestos sobre SQLCipher, disco y reloj
//! reales, para las pruebas de este crate.
use crate::{
    DiskFiles, SystemEntropy,
    test_support::exchange,
    vault::{Side, SourceVault, Vault, ViewerVault},
};
use sealedlines_app::{
    AppError, ExportResult, OperationId, Output, Reservation, VaultError, cases,
    drafting::Drafting,
    grant, import, initial,
    ports::{AnyStore, CaseIndex as _, SourceStore, ViewerStore},
    request, retry,
    test_support::internals,
};
use sealedlines_protocol::{
    Decision, ImportResult, Operation, SourceCase, SourcePreview, ViewerCase,
    transcript::ImportSession,
};
use std::path::Path;

/// [`import::read_exchange`] sobre el disco real.
pub(crate) fn read_exchange(path: &Path) -> Result<Vec<u8>, AppError> {
    import::read_exchange(&DiskFiles, path)
}
/// [`import::read_transcript`] sobre el disco real.
pub(crate) fn read_transcript(path: &Path) -> Result<ImportSession, AppError> {
    internals::read_transcript(&DiskFiles, path)
}
/// [`import::read_bounded`] sobre el disco real.
pub(crate) fn read_bounded(path: &Path, limit: usize) -> Result<Vec<u8>, AppError> {
    internals::read_bounded(&DiskFiles, path, limit)
}
/// [`initial::commit_initial`] sobre almacén, disco y reloj reales.
pub(crate) fn commit_initial(
    vault: &mut SourceVault,
    source: SourceCase,
    preview: SourcePreview,
    output: Output<'_>,
    confirm_all: bool,
) -> Result<ExportResult, AppError> {
    let store: &mut dyn SourceStore = vault;
    initial::commit_initial(
        &mut exchange(store, &mut SystemEntropy),
        &mut Drafting::default(),
        source,
        preview,
        output,
        confirm_all,
    )
    .map(|committed| committed.result)
}
/// [`grant::deny_request`] sobre almacén, disco y reloj reales.
pub(crate) fn deny_request(
    vault: &mut SourceVault,
    id: &str,
    preview: SourcePreview,
) -> Result<ExportResult, AppError> {
    let store: &mut dyn SourceStore = vault;
    let mut entropy = SystemEntropy;
    grant::deny_request(&mut exchange(store, &mut entropy), id, preview).map(|denied| denied.result)
}
/// [`grant::deny_request`] o [`grant::grant_request`], según la decisión,
/// sobre almacén, disco y reloj reales, con el medio por el que saldría una
/// concesión.
pub(crate) fn decide_request(
    vault: &mut SourceVault,
    id: &str,
    preview: SourcePreview,
    decision: Decision,
    output: Output<'_>,
) -> Result<ExportResult, AppError> {
    let store: &mut dyn SourceStore = vault;
    let mut entropy = SystemEntropy;
    let ports = &mut exchange(store, &mut entropy);
    match decision {
        Decision::Deny => grant::deny_request(ports, id, preview),
        Decision::Approve { confirm_all } => {
            grant::grant_request(ports, id, preview, confirm_all, output)
        }
    }
    .map(|decided| decided.result)
}
/// [`initial::accept_initial`] sobre el almacén real.
pub(crate) fn accept_initial(vault: &mut ViewerVault, bytes: &[u8]) -> Result<String, AppError> {
    internals::accept_initial(vault, bytes)
}
/// [`grant::accept_grant`] sobre el almacén real.
pub(crate) fn accept_grant(
    vault: &mut ViewerVault,
    id: &str,
    bytes: &[u8],
) -> Result<ImportResult, AppError> {
    internals::accept_grant(vault, id, bytes)
}
/// [`request::make_request`] sobre almacén, disco y reloj reales.
pub(crate) fn make_request(
    vault: &mut ViewerVault,
    id: &str,
    position: u16,
    output: Output<'_>,
) -> Result<ExportResult, AppError> {
    let store: &mut dyn ViewerStore = vault;
    request::make_request(
        &mut exchange(store, &mut SystemEntropy),
        id,
        position,
        output,
    )
    .map(|made| made.result)
}
/// Nombre de una salida tal como lo escribe una prueba: el texto guardado o
/// el identificador que devolvió un caso de uso.
pub(crate) trait StoredName {
    /// Identificador de la salida.
    fn operation_id(&self) -> OperationId;
}
impl StoredName for str {
    fn operation_id(&self) -> OperationId {
        OperationId::from_stored(self.to_owned())
    }
}
impl StoredName for String {
    fn operation_id(&self) -> OperationId {
        self.as_str().operation_id()
    }
}
impl StoredName for OperationId {
    fn operation_id(&self) -> OperationId {
        self.clone()
    }
}

/// Un almacén real, del lado que sea, para los casos de uso que valen en
/// los dos modos.
pub(crate) trait EitherSide {
    /// El almacén tal como lo pide un caso de uso de los dos modos.
    fn any(&mut self) -> AnyStore<'_>;
}
impl EitherSide for SourceVault {
    fn any(&mut self) -> AnyStore<'_> {
        AnyStore::Source(self)
    }
}
impl EitherSide for ViewerVault {
    fn any(&mut self) -> AnyStore<'_> {
        AnyStore::Viewer(self)
    }
}

/// [`retry::retry_export`] sobre almacén, disco y reloj reales.
pub(crate) fn retry_export(
    vault: &mut impl EitherSide,
    id: &str,
    operation: &(impl StoredName + ?Sized),
    output: Output<'_>,
) -> Result<ExportResult, AppError> {
    let mut store = vault.any();
    retry::retry_export(
        &mut exchange(&mut store, &mut SystemEntropy),
        id,
        &operation.operation_id(),
        output,
    )
    .map(|retried| retried.result)
}

/// Lo que las pruebas del almacén piden con la forma que tenía antes de
/// los puertos: las salidas por su texto guardado y el borrado confirmado.
pub(crate) trait ByStoredText {
    /// Salidas de un expediente y si constan como escritas.
    fn operations(&self, id: &str) -> Result<Vec<(String, bool)>, VaultError>;
    /// [`cases::delete_case`] sobre el almacén real.
    fn delete_case_with(&mut self, id: &str, confirmed: bool) -> Result<(), AppError>;
}

impl<M: Side> ByStoredText for Vault<M> {
    fn operations(&self, id: &str) -> Result<Vec<(String, bool)>, VaultError> {
        Ok(self
            .outputs(id)?
            .into_iter()
            .map(|output| (output.operation_id.as_str().to_owned(), output.written))
            .collect())
    }
    fn delete_case_with(&mut self, id: &str, confirmed: bool) -> Result<(), AppError> {
        cases::delete_case(self, id, confirmed)
    }
}

/// Guarda una fila tal cual, con una salida de bytes arbitrarios, para
/// provocar conflictos que los casos de uso no producen.
pub(crate) fn save_raw_output(
    vault: &mut ViewerVault,
    case: &ViewerCase,
    operation: &str,
    bytes: &[u8],
) -> Result<(), VaultError> {
    let operation_id = operation.operation_id();
    let reservation = Reservation {
        operation_id: &operation_id,
        kind: Operation::Request,
        bytes,
    };
    vault.save_viewer(case, Some(reservation))
}
