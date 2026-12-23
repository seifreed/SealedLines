//! Composición para las pruebas con SQLCipher y disco reales: los casos de
//! uso de `app` sobre los adaptadores de este árbol, con la firma que tenían
//! antes de trabajar contra puertos.
use super::{DiskFiles, SystemClock, vault::Vault};
use crate::{
    ImportResult, SourceCase, SourcePreview,
    app::{
        AppError, ExportResult, Output, grant, import, initial, ports::Exchange, request, retry,
    },
    transcript::ImportSession,
};
use std::path::Path;

fn exchange(vault: &mut Vault) -> Exchange<'_> {
    Exchange {
        store: vault,
        files: &DiskFiles,
        clock: &SystemClock,
    }
}

pub(crate) fn read_exchange(path: &Path) -> Result<Vec<u8>, AppError> {
    import::read_exchange(&DiskFiles, path)
}
pub(crate) fn read_transcript(path: &Path) -> Result<ImportSession, AppError> {
    import::read_transcript(&DiskFiles, path)
}
pub(crate) fn read_bounded(path: &Path, limit: usize) -> Result<Vec<u8>, AppError> {
    import::read_bounded(&DiskFiles, path, limit)
}
pub(crate) fn commit_initial(
    vault: &mut Vault,
    source: SourceCase,
    preview: SourcePreview,
    output: Option<Output<'_>>,
    confirm_all: bool,
) -> Result<ExportResult, AppError> {
    initial::commit_initial(&mut exchange(vault), source, preview, output, confirm_all)
}
pub(crate) fn decide_request(
    vault: &mut Vault,
    id: &str,
    preview: SourcePreview,
    approve: bool,
    output: Option<Output<'_>>,
    confirm_all: bool,
) -> Result<ExportResult, AppError> {
    grant::decide_request(
        &mut exchange(vault),
        id,
        preview,
        approve,
        output,
        confirm_all,
    )
}
pub(crate) fn accept_initial(vault: &mut Vault, bytes: &[u8]) -> Result<String, AppError> {
    initial::accept_initial(vault, bytes)
}
pub(crate) fn accept_grant(
    vault: &mut Vault,
    id: &str,
    bytes: &[u8],
) -> Result<ImportResult, AppError> {
    grant::accept_grant(vault, id, bytes)
}
pub(crate) fn make_request(
    vault: &mut Vault,
    id: &str,
    position: u16,
    output: Option<Output<'_>>,
) -> Result<ExportResult, AppError> {
    request::make_request(&mut exchange(vault), id, position, output)
}
pub(crate) fn retry_export(
    vault: &mut Vault,
    id: &str,
    operation: &str,
    output: Option<Output<'_>>,
) -> Result<ExportResult, AppError> {
    retry::retry_export(&mut exchange(vault), id, operation, output)
}
