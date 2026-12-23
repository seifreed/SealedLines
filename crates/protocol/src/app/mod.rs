//! Servicio local: comprometer antes de escribir, recuperar sin volver a firmar.
use crate::{
    Document, Error, ImportResult, Operation, SourceCase, SourcePreview, ViewerCase,
    codes::{self, CodeError},
    read_compact, read_document,
    store::vault::{Mode, Vault, VaultError},
    transcript::{INPUT_LIMIT, ImportError, ImportSession},
    verify_initial,
};
use std::{
    io::{Read, Write},
    path::Path,
};

#[derive(Debug, PartialEq, Eq)]
pub enum AppError {
    Protocol(Error),
    Vault(VaultError),
    Import(ImportError),
    Codes(CodeError),
    Input,
}
impl From<Error> for AppError {
    fn from(e: Error) -> Self {
        Self::Protocol(e)
    }
}
impl From<VaultError> for AppError {
    fn from(e: VaultError) -> Self {
        Self::Vault(e)
    }
}
impl From<ImportError> for AppError {
    fn from(e: ImportError) -> Self {
        Self::Import(e)
    }
}
impl From<CodeError> for AppError {
    fn from(e: CodeError) -> Self {
        Self::Codes(e)
    }
}
impl AppError {
    /// Código estable para diagnóstico; no contiene datos del usuario.
    pub fn code(&self) -> &'static str {
        match self {
            Self::Protocol(e) => e.code(),
            Self::Vault(e) => e.code(),
            Self::Import(e) => e.code(),
            Self::Codes(e) => e.code(),
            Self::Input => "APP_INPUT",
        }
    }
}
impl std::fmt::Display for AppError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Protocol(e) => e.fmt(f),
            Self::Vault(e) => e.fmt(f),
            Self::Import(e) => e.fmt(f),
            Self::Codes(e) => e.fmt(f),
            Self::Input => f.write_str("Archivo incompatible o ilegible"),
        }
    }
}
impl std::error::Error for AppError {}

#[derive(Debug, PartialEq, Eq)]
pub enum ExportResult {
    Cancelled,
    Denied,
    Written {
        receipt_id: String,
        operation_id: String,
    },
    Pending {
        receipt_id: String,
        operation_id: String,
    },
    /// Salida comprometida y guardada para mostrarla como códigos, sin archivo.
    Reserved {
        receipt_id: String,
        operation_id: String,
    },
}

/// Medio elegido por la persona para una salida ya revisada.
#[derive(Clone, Copy)]
pub enum Output<'a> {
    /// Archivo de intercambio en la ruta elegida en el diálogo nativo.
    File(&'a Path),
    /// Códigos en pantalla: se reserva la salida y no se escribe ningún archivo.
    Codes,
}

pub fn read_exchange(path: &Path) -> Result<Vec<u8>, AppError> {
    read_bounded(path, crate::DELIVERY_LIMIT)
}
/// Lee una conversación exportada. La extensión decide la fuente: `.txt`
/// para WhatsApp y `.json` para un chat de Telegram Desktop.
pub fn read_transcript(path: &Path) -> Result<ImportSession, AppError> {
    let extension = path.extension().and_then(|e| e.to_str());
    let telegram = extension.is_some_and(|e| e.eq_ignore_ascii_case("json"));
    if !telegram && !extension.is_some_and(|e| e.eq_ignore_ascii_case("txt")) {
        tracing::warn!(
            event_name = "file.read_rejected",
            reason = "extension",
            error_code = ImportError::Input.code(),
            "Archivo de conversación rechazado por su extensión"
        );
        return Err(ImportError::Input.into());
    }
    let bytes = read_bounded(path, INPUT_LIMIT).map_err(|error| match error {
        AppError::Protocol(Error::Limit) => AppError::Import(ImportError::Size),
        AppError::Input => AppError::Import(ImportError::Input),
        other => other,
    })?;
    Ok(if telegram {
        ImportSession::parse_telegram(&bytes)?
    } else {
        ImportSession::parse(&bytes)?
    })
}
/// Rechazo de lectura: solo el motivo, el tipo de error de E/S y el límite.
fn read_rejected(
    reason: &'static str,
    kind: Option<std::io::ErrorKind>,
    limit: usize,
    error: AppError,
) -> AppError {
    tracing::warn!(
        event_name = "file.read_rejected",
        reason,
        limit,
        error_code = error.code(),
        error_type = kind.map(tracing::field::debug),
        "Archivo de entrada rechazado"
    );
    error
}
fn read_bounded(path: &Path, limit: usize) -> Result<Vec<u8>, AppError> {
    let mut options = std::fs::OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK);
    }
    let file = options
        .open(path)
        .map_err(|e| read_rejected("open", Some(e.kind()), limit, AppError::Input))?;
    if !file
        .metadata()
        .map_err(|e| read_rejected("metadata", Some(e.kind()), limit, AppError::Input))?
        .is_file()
    {
        return Err(read_rejected("not_regular", None, limit, AppError::Input));
    }
    let mut bytes = Vec::new();
    file.take(limit as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| read_rejected("read", Some(e.kind()), limit, AppError::Input))?;
    if bytes.len() > limit {
        return Err(read_rejected("limit", None, limit, Error::Limit.into()));
    }
    tracing::debug!(
        event_name = "file.read",
        bytes = bytes.len(),
        "Archivo de entrada leído"
    );
    Ok(bytes)
}

/// Resultado como etiqueta fija: las variantes llevan identificadores que no
/// pueden salir en un registro.
fn export_token(result: &ExportResult) -> &'static str {
    match result {
        ExportResult::Cancelled => "cancelled",
        ExportResult::Denied => "denied",
        ExportResult::Written { .. } => "written",
        ExportResult::Pending { .. } => "pending",
        ExportResult::Reserved { .. } => "reserved",
    }
}
fn import_token(result: ImportResult) -> &'static str {
    match result {
        ImportResult::Applied => "applied",
        ImportResult::AlreadyApplied => "already_applied",
    }
}
/// Un único evento de resultado por acción, con el nombre literal en el punto de uso.
macro_rules! resolved {
    ($name:literal, $result:expr) => {{
        let result: ExportResult = $result;
        // El controlador anota el resultado visible; aquí solo queda el detalle.
        tracing::debug!(
            event_name = $name,
            result = export_token(&result),
            "Acción de intercambio resuelta"
        );
        result
    }};
}

pub fn commit_initial(
    vault: &mut Vault,
    mut source: SourceCase,
    preview: SourcePreview,
    output: Option<Output<'_>>,
    confirm_all: bool,
) -> Result<ExportResult, AppError> {
    vault.require(Mode::Source)?;
    let Some(output) = output else {
        return Ok(resolved!("delivery.initial", ExportResult::Cancelled));
    };
    let bytes = source
        .decide(preview, true, confirm_all)?
        .ok_or(Error::Profile)?;
    fits(output, bytes.len())?;
    let operation = vault.reserve_source(&source, None)?;
    let result = publish(vault, source.receipt_id(), &operation, output)?;
    Ok(resolved!("delivery.initial", result))
}
pub fn decide_request(
    vault: &mut Vault,
    id: &str,
    preview: SourcePreview,
    approve: bool,
    output: Option<Output<'_>>,
    confirm_all: bool,
) -> Result<ExportResult, AppError> {
    vault.require(Mode::Source)?;
    if approve && output.is_none() {
        return Ok(resolved!("delivery.decision", ExportResult::Cancelled));
    }
    let mut source = vault.load_source(id)?;
    let bytes = source.decide(preview, approve, confirm_all)?;
    let Some(bytes) = bytes else {
        vault.save_source(&source)?;
        return Ok(resolved!("delivery.decision", ExportResult::Denied));
    };
    let output = output.ok_or(AppError::Input)?;
    fits(output, bytes.len())?;
    let envelope = read_document(Document::Envelope, &bytes)?;
    let (_, payload) = read_compact(envelope["delivery"].as_str().ok_or(Error::Format)?)?;
    let payload = read_document(Document::Delivery, &payload)?;
    let request = payload["requestId"].as_str().ok_or(Error::Format)?;
    let operation = vault.reserve_source(&source, Some(request))?;
    let result = publish(vault, id, &operation, output)?;
    Ok(resolved!("delivery.decision", result))
}
pub fn accept_initial(vault: &mut Vault, bytes: &[u8]) -> Result<String, AppError> {
    vault.require(Mode::Viewer)?;
    let verified = verify_initial(bytes)?;
    let id = verified.receipt_id().to_owned();
    let (case, result) = if vault.contains_case(&id)? {
        let mut case = vault.load_viewer(&id)?;
        let result = case.incorporate_unsaved(bytes)?;
        (case, result)
    } else {
        (ViewerCase::open(verified)?, ImportResult::Applied)
    };
    vault.save_viewer(&case)?;
    // El controlador anuncia la entrega aceptada; aquí solo queda el detalle.
    tracing::debug!(
        event_name = "delivery.accept_initial",
        result = import_token(result),
        bytes = bytes.len(),
        "Entrega inicial incorporada y guardada"
    );
    Ok(id)
}
pub fn accept_grant(vault: &mut Vault, id: &str, bytes: &[u8]) -> Result<ImportResult, AppError> {
    vault.require(Mode::Viewer)?;
    if read_document(Document::Envelope, bytes)?["kind"] != Operation::Grant.as_str() {
        tracing::warn!(
            event_name = "delivery.rejected",
            reason = "kind",
            error_code = Error::Format.code(),
            "El archivo no es una ampliación"
        );
        return Err(Error::Format.into());
    }
    let mut case = vault.load_viewer(id)?;
    let result = case.incorporate_unsaved(bytes)?;
    vault.save_viewer(&case)?;
    tracing::debug!(
        event_name = "delivery.accept_grant",
        result = import_token(result),
        bytes = bytes.len(),
        "Ampliación incorporada y guardada"
    );
    Ok(result)
}
pub fn make_request(
    vault: &mut Vault,
    id: &str,
    position: u16,
    output: Option<Output<'_>>,
) -> Result<ExportResult, AppError> {
    vault.require(Mode::Viewer)?;
    let Some(output) = output else {
        return Ok(resolved!("request.make", ExportResult::Cancelled));
    };
    let mut case = vault.load_viewer(id)?;
    case.make_request(position)?;
    fits(output, case.request_bytes(position)?.len())?;
    let operation = vault.reserve_request(&case, position)?;
    let result = publish(vault, id, &operation, output)?;
    Ok(resolved!("request.make", result))
}
/// Una salida reservada por este mismo almacén no supera sus comprobaciones:
/// fallo de integridad de datos propios, anotado una sola vez con el paso.
pub(crate) fn outbox_mismatch(mode: Mode, step: &'static str, error: Error) -> Error {
    tracing::error!(
        event_name = "delivery.retry_mismatch",
        mode = mode.name(),
        step,
        error_code = error.code(),
        "La salida reservada no supera la comprobación con el estado del caso"
    );
    error
}
pub fn retry_export(
    vault: &mut Vault,
    id: &str,
    operation: &str,
    output: Option<Output<'_>>,
) -> Result<ExportResult, AppError> {
    let Some(output) = output else {
        return Ok(resolved!("delivery.retry", ExportResult::Cancelled));
    };
    let bytes = vault.outbox(id, operation)?;
    fits(output, bytes.len())?;
    // La salida reservada debe ser exactamente la que el caso volvería a emitir.
    let mode = vault.mode();
    let mismatch = |step: &'static str, error: Error| outbox_mismatch(mode, step, error);
    if vault.mode() == Mode::Viewer {
        let case = vault.load_viewer(id)?;
        let request =
            read_document(Document::Envelope, &bytes).map_err(|e| mismatch("document", e))?;
        let position = request["slot"]
            .as_u64()
            .and_then(|slot| u16::try_from(slot).ok())
            .ok_or_else(|| mismatch("slot", Error::Format))?;
        if case.request_bytes(position)? != bytes {
            return Err(mismatch("state", Error::RequestMismatch).into());
        }
    } else {
        let case = vault.load_source(id)?;
        let request = if operation == Operation::Initial.as_str() {
            None
        } else {
            Some(operation)
        };
        if case.retry_export(request)? != bytes {
            return Err(mismatch("state", Error::Profile).into());
        }
    }
    let result = publish(vault, id, operation, output)?;
    Ok(resolved!("delivery.retry", result))
}
/// Antes de comprometer nada: una salida que no cabe en códigos no se reserva.
fn fits(output: Output<'_>, length: usize) -> Result<(), AppError> {
    if matches!(output, Output::Codes)
        && let Err(error) = codes::check_size(length)
    {
        tracing::warn!(
            event_name = "codes.rejected",
            reason = "size",
            bytes = length,
            limit = codes::MAX_TRANSFER,
            error_code = error.code(),
            "La salida no cabe en un envío por códigos; no se ha reservado"
        );
        return Err(error.into());
    }
    Ok(())
}
fn publish(
    vault: &mut Vault,
    id: &str,
    operation: &str,
    output: Output<'_>,
) -> Result<ExportResult, AppError> {
    let bytes = vault.outbox(id, operation)?;
    let Output::File(path) = output else {
        // Nada se escribe: la salida queda guardada y sin marcar como escrita.
        return Ok(ExportResult::Reserved {
            receipt_id: id.into(),
            operation_id: operation.into(),
        });
    };
    let pending = || ExportResult::Pending {
        receipt_id: id.into(),
        operation_id: operation.into(),
    };
    if let Err((step, error)) = write_export(&bytes, path) {
        let kind = error.kind();
        if step == "persist" && kind == std::io::ErrorKind::AlreadyExists {
            tracing::warn!(
                event_name = "file.overwrite_refused",
                step,
                error_type = ?kind,
                "El destino ya existe y no se sustituye; la salida queda pendiente"
            );
        } else {
            tracing::warn!(
                event_name = "delivery.pending",
                step,
                error_type = ?kind,
                "No se pudo escribir el archivo; la salida queda pendiente"
            );
        }
        return Ok(pending());
    }
    // El motivo exacto ya lo registra el almacén; aquí consta la consecuencia.
    if let Err(error) = vault.mark_written(id, operation) {
        tracing::warn!(
            event_name = "delivery.pending",
            step = "mark_written",
            error_code = error.code(),
            "Archivo escrito sin poder anotarlo; la salida queda pendiente"
        );
        return Ok(pending());
    }
    tracing::info!(
        event_name = "delivery.written",
        bytes = bytes.len(),
        "Archivo de intercambio escrito"
    );
    Ok(ExportResult::Written {
        receipt_id: id.into(),
        operation_id: operation.into(),
    })
}
/// Devuelve el paso que falló junto al error; quien llama deja el único registro.
fn write_export(bytes: &[u8], path: &Path) -> Result<(), (&'static str, std::io::Error)> {
    let parent = path
        .parent()
        .ok_or_else(|| ("parent", std::io::ErrorKind::InvalidInput.into()))?;
    let mut temporary = tempfile::NamedTempFile::new_in(parent).map_err(|e| ("tempfile", e))?;
    temporary.write_all(bytes).map_err(|e| ("write", e))?;
    temporary.as_file().sync_all().map_err(|e| ("sync", e))?;
    #[cfg(not(windows))]
    {
        temporary
            .persist_noclobber(path)
            .map_err(|e| ("persist", e.error))?;
        std::fs::File::open(parent)
            .and_then(|directory| directory.sync_all())
            .map_err(|e| ("dir_sync", e))
    }
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        use windows_sys::Win32::Storage::FileSystem::{MOVEFILE_WRITE_THROUGH, MoveFileExW};
        let temporary = temporary.into_temp_path();
        let wide = |p: &Path| -> std::io::Result<Vec<u16>> {
            let mut s: Vec<u16> = p.as_os_str().encode_wide().collect();
            if s.contains(&0) {
                return Err(std::io::ErrorKind::InvalidInput.into());
            }
            s.push(0);
            Ok(s)
        };
        let from = wide(&temporary).map_err(|e| ("persist", e))?;
        let to = wide(path).map_err(|e| ("persist", e))?;
        // Mismo volumen, sin REPLACE_EXISTING y con confirmación de escritura nativa.
        if unsafe { MoveFileExW(from.as_ptr(), to.as_ptr(), MOVEFILE_WRITE_THROUGH) } == 0 {
            return Err(("persist", std::io::Error::last_os_error()));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
