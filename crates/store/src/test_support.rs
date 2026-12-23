//! Composición para las pruebas con SQLCipher y disco reales: los casos de
//! uso de `app` sobre los adaptadores de este árbol, con la firma que tenían
//! antes de trabajar contra puertos. Solo existe con la característica
//! `testing`, que se activa desde dev-dependencies.
use super::{DiskFiles, SystemClock, vault::Vault};
use sealedlines_app::{
    AppError, ExportResult, Output, grant, import, initial, ports::Exchange, request, retry,
};
use sealedlines_protocol::{ImportResult, SourceCase, SourcePreview, transcript::ImportSession};
use std::path::Path;

fn exchange(vault: &mut Vault) -> Exchange<'_> {
    Exchange {
        store: vault,
        files: &DiskFiles,
        clock: &SystemClock,
    }
}

/// [`import::read_exchange`] sobre el disco real.
pub fn read_exchange(path: &Path) -> Result<Vec<u8>, AppError> {
    import::read_exchange(&DiskFiles, path)
}
/// [`import::read_transcript`] sobre el disco real.
pub fn read_transcript(path: &Path) -> Result<ImportSession, AppError> {
    import::read_transcript(&DiskFiles, path)
}
/// [`import::read_bounded`] sobre el disco real.
pub fn read_bounded(path: &Path, limit: usize) -> Result<Vec<u8>, AppError> {
    import::read_bounded(&DiskFiles, path, limit)
}
/// [`initial::commit_initial`] sobre almacén, disco y reloj reales.
pub fn commit_initial(
    vault: &mut Vault,
    source: SourceCase,
    preview: SourcePreview,
    output: Option<Output<'_>>,
    confirm_all: bool,
) -> Result<ExportResult, AppError> {
    initial::commit_initial(&mut exchange(vault), source, preview, output, confirm_all)
}
/// [`grant::decide_request`] sobre almacén, disco y reloj reales.
pub fn decide_request(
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
/// [`initial::accept_initial`] sobre el almacén real.
pub fn accept_initial(vault: &mut Vault, bytes: &[u8]) -> Result<String, AppError> {
    initial::accept_initial(vault, bytes)
}
/// [`grant::accept_grant`] sobre el almacén real.
pub fn accept_grant(vault: &mut Vault, id: &str, bytes: &[u8]) -> Result<ImportResult, AppError> {
    grant::accept_grant(vault, id, bytes)
}
/// [`request::make_request`] sobre almacén, disco y reloj reales.
pub fn make_request(
    vault: &mut Vault,
    id: &str,
    position: u16,
    output: Option<Output<'_>>,
) -> Result<ExportResult, AppError> {
    request::make_request(&mut exchange(vault), id, position, output)
}
/// [`retry::retry_export`] sobre almacén, disco y reloj reales.
pub fn retry_export(
    vault: &mut Vault,
    id: &str,
    operation: &str,
    output: Option<Output<'_>>,
) -> Result<ExportResult, AppError> {
    retry::retry_export(&mut exchange(vault), id, operation, output)
}
