//! Servicio local: comprometer antes de escribir, recuperar sin volver a firmar.
use crate::{
    Document, Error, ImportResult, SourceCase, SourcePreview, ViewerCase, read_compact,
    read_document,
    transcript::{INPUT_LIMIT, ImportError, ImportSession},
    vault::{Mode, Vault, VaultError},
    verify_initial,
};
use std::{
    fs::File,
    io::{Read, Write},
    path::Path,
};

#[derive(Debug, PartialEq, Eq)]
pub enum AppError {
    Protocol(Error),
    Vault(VaultError),
    Import(ImportError),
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
impl AppError {
    /// Código estable para diagnóstico; no contiene datos del usuario.
    pub fn code(&self) -> &'static str {
        match self {
            Self::Protocol(e) => e.code(),
            Self::Vault(e) => e.code(),
            Self::Import(e) => e.code(),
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
}

pub fn read_exchange(path: &Path) -> Result<Vec<u8>, AppError> {
    read_bounded(path, crate::DELIVERY_LIMIT)
}
pub fn read_transcript(path: &Path) -> Result<ImportSession, AppError> {
    if !path
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("txt"))
    {
        return Err(AppError::Input);
    }
    let bytes = read_bounded(path, INPUT_LIMIT).map_err(|error| match error {
        AppError::Protocol(Error::Limit) => AppError::Import(ImportError::Size),
        other => other,
    })?;
    Ok(ImportSession::parse(&bytes)?)
}
fn read_bounded(path: &Path, limit: usize) -> Result<Vec<u8>, AppError> {
    let mut options = std::fs::OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK);
    }
    let file = options.open(path).map_err(|_| AppError::Input)?;
    if !file.metadata().map_err(|_| AppError::Input)?.is_file() {
        return Err(AppError::Input);
    }
    let mut bytes = Vec::new();
    file.take(limit as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| AppError::Input)?;
    if bytes.len() > limit {
        return Err(Error::Limit.into());
    }
    Ok(bytes)
}

pub fn commit_initial(
    vault: &mut Vault,
    mut source: SourceCase,
    preview: SourcePreview,
    path: Option<&Path>,
    confirm_all: bool,
) -> Result<ExportResult, AppError> {
    vault.require(Mode::Source)?;
    let Some(path) = path else {
        return Ok(ExportResult::Cancelled);
    };
    source
        .decide(preview, true, confirm_all)?
        .ok_or(Error::Profile)?;
    let operation = vault.reserve_source(&source, None)?;
    publish(vault, source.receipt_id(), &operation, path)
}
pub fn decide_request(
    vault: &mut Vault,
    id: &str,
    preview: SourcePreview,
    approve: bool,
    path: Option<&Path>,
    confirm_all: bool,
) -> Result<ExportResult, AppError> {
    vault.require(Mode::Source)?;
    if approve && path.is_none() {
        return Ok(ExportResult::Cancelled);
    }
    let mut source = vault.load_source(id)?;
    let bytes = source.decide(preview, approve, confirm_all)?;
    let Some(bytes) = bytes else {
        vault.save_source(&source)?;
        return Ok(ExportResult::Denied);
    };
    let envelope = read_document(Document::Envelope, &bytes)?;
    let (_, payload) = read_compact(envelope["delivery"].as_str().ok_or(Error::Format)?)?;
    let payload = read_document(Document::Delivery, &payload)?;
    let request = payload["requestId"].as_str().ok_or(Error::Format)?;
    let operation = vault.reserve_source(&source, Some(request))?;
    publish(vault, id, &operation, path.ok_or(AppError::Input)?)
}
pub fn accept_initial(vault: &mut Vault, bytes: &[u8]) -> Result<String, AppError> {
    vault.require(Mode::Viewer)?;
    let verified = verify_initial(bytes)?;
    let id = verified.receipt_id().to_owned();
    let case = if vault.contains_case(&id)? {
        let mut case = vault.load_viewer(&id)?;
        case.incorporate(bytes)?;
        case
    } else {
        ViewerCase::open(verified)?
    };
    vault.save_viewer(&case)?;
    Ok(id)
}
pub fn accept_grant(vault: &mut Vault, id: &str, bytes: &[u8]) -> Result<ImportResult, AppError> {
    vault.require(Mode::Viewer)?;
    if read_document(Document::Envelope, bytes)?["kind"] != "grant" {
        return Err(Error::Format.into());
    }
    let mut case = vault.load_viewer(id)?;
    let result = case.incorporate(bytes)?;
    vault.save_viewer(&case)?;
    Ok(result)
}
pub fn make_request(
    vault: &mut Vault,
    id: &str,
    position: u16,
    path: Option<&Path>,
) -> Result<ExportResult, AppError> {
    vault.require(Mode::Viewer)?;
    let Some(path) = path else {
        return Ok(ExportResult::Cancelled);
    };
    let mut case = vault.load_viewer(id)?;
    case.make_request(position)?;
    let operation = vault.reserve_request(&case, position)?;
    publish(vault, id, &operation, path)
}
pub fn retry_export(
    vault: &mut Vault,
    id: &str,
    operation: &str,
    path: Option<&Path>,
) -> Result<ExportResult, AppError> {
    let Some(path) = path else {
        return Ok(ExportResult::Cancelled);
    };
    let bytes = vault.outbox(id, operation)?;
    if vault.mode() == Mode::Viewer {
        let case = vault.load_viewer(id)?;
        let request = read_document(Document::Envelope, &bytes)?;
        let position = request["slot"].as_u64().ok_or(Error::Format)? as u16;
        if case.request_bytes(position)? != bytes {
            return Err(Error::RequestMismatch.into());
        }
    } else {
        let case = vault.load_source(id)?;
        let request = if operation == "initial" {
            None
        } else {
            Some(operation)
        };
        if case.retry_export(request)? != bytes {
            return Err(Error::Profile.into());
        }
    }
    publish(vault, id, operation, path)
}
fn publish(
    vault: &mut Vault,
    id: &str,
    operation: &str,
    path: &Path,
) -> Result<ExportResult, AppError> {
    let bytes = vault.outbox(id, operation)?;
    if write_export(&bytes, path).is_err() || vault.mark_written(id, operation).is_err() {
        return Ok(ExportResult::Pending {
            receipt_id: id.into(),
            operation_id: operation.into(),
        });
    }
    Ok(ExportResult::Written {
        receipt_id: id.into(),
        operation_id: operation.into(),
    })
}
fn write_export(bytes: &[u8], path: &Path) -> std::io::Result<()> {
    let parent = path.parent().ok_or(std::io::ErrorKind::InvalidInput)?;
    let mut temporary = tempfile::NamedTempFile::new_in(parent)?;
    temporary.write_all(bytes)?;
    temporary.as_file().sync_all()?;
    #[cfg(not(windows))]
    {
        temporary.persist_noclobber(path).map_err(|e| e.error)?;
        File::open(parent)?.sync_all()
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
        let from = wide(&temporary)?;
        let to = wide(path)?;
        // Mismo volumen, sin REPLACE_EXISTING y con confirmación de escritura nativa.
        if unsafe { MoveFileExW(from.as_ptr(), to.as_ptr(), MOVEFILE_WRITE_THROUGH) } == 0 {
            return Err(std::io::Error::last_os_error());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use zeroize::Zeroizing;
    fn phrase() -> Zeroizing<String> {
        Zeroizing::new("frase exclusiva del ensayo de archivos".into())
    }
    fn directory() -> tempfile::TempDir {
        let directory = tempfile::tempdir().unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(directory.path(), std::fs::Permissions::from_mode(0o700))
                .unwrap();
        }
        directory
    }
    fn source() -> SourceCase {
        let mut session =
            ImportSession::parse(include_bytes!("../../../examples/whatsapp/android.txt")).unwrap();
        let review = session.review_range(2, 4).unwrap();
        SourceCase::new(
            session.accept(review, true, true, true).unwrap(),
            "Destino ficticio".into(),
        )
        .unwrap()
    }
    #[test]
    fn v05_v19_v20_real_files_two_vaults_retry_and_cancel() {
        let _serial = crate::vault::TEST_LOCK.lock().unwrap();
        let directory = directory();
        let source_path = directory.path().join("source.db");
        let viewer_path = directory.path().join("viewer.db");
        let mut source_vault =
            Vault::create(&source_path, Mode::Source, phrase(), phrase()).unwrap();
        let mut viewer_vault =
            Vault::create(&viewer_path, Mode::Viewer, phrase(), phrase()).unwrap();
        let draft = source();
        let preview = draft.preview_initial(&[3]).unwrap();
        assert_eq!(
            commit_initial(&mut source_vault, draft, preview, None, false).unwrap(),
            ExportResult::Cancelled
        );
        assert!(source_vault.list_cases(0).unwrap().is_empty());
        let draft = source();
        let preview = draft.preview_initial(&[3]).unwrap();
        let initial_path = directory.path().join("initial.slines");
        let result = commit_initial(
            &mut source_vault,
            draft,
            preview,
            Some(&initial_path),
            false,
        )
        .unwrap();
        let ExportResult::Written { receipt_id: id, .. } = result else {
            panic!("Se debe crear la entrega");
        };
        let duplicate = source();
        let preview = duplicate.preview_initial(&[3]).unwrap();
        let forbidden = directory.path().join("duplicate.slines");
        assert_eq!(
            commit_initial(
                &mut source_vault,
                duplicate,
                preview,
                Some(&forbidden),
                false
            ),
            Err(AppError::Vault(VaultError::Write))
        );
        assert!(!forbidden.exists());
        assert_eq!(source_vault.list_cases(0).unwrap().len(), 1);
        let original = std::fs::read(&initial_path).unwrap();
        assert!(matches!(
            retry_export(&mut source_vault, &id, "initial", Some(&initial_path)).unwrap(),
            ExportResult::Pending { .. }
        ));
        assert_eq!(std::fs::read(&initial_path).unwrap(), original);
        accept_initial(&mut viewer_vault, &read_exchange(&initial_path).unwrap()).unwrap();
        let request_path = directory.path().join("request.slines");
        assert!(matches!(
            make_request(&mut viewer_vault, &id, 2, Some(&request_path)).unwrap(),
            ExportResult::Written { .. }
        ));
        source_vault.lock();
        viewer_vault.lock();
        let mut source_vault = Vault::unlock(&source_path, Mode::Source, phrase()).unwrap();
        let mut viewer_vault = Vault::unlock(&viewer_path, Mode::Viewer, phrase()).unwrap();
        let request = read_exchange(&request_path).unwrap();
        let case = source_vault.load_source(&id).unwrap();
        let preview = case.preview_request(&request).unwrap();
        let absent = directory.path().join("absent").join("grant.slines");
        let result =
            decide_request(&mut source_vault, &id, preview, true, Some(&absent), false).unwrap();
        let ExportResult::Pending { operation_id, .. } = result else {
            panic!("Salida recuperable");
        };
        let grant_path = directory.path().join("grant.slines");
        assert!(matches!(
            retry_export(&mut source_vault, &id, &operation_id, Some(&grant_path)).unwrap(),
            ExportResult::Written { .. }
        ));
        let grant = read_exchange(&grant_path).unwrap();
        assert_eq!(
            accept_grant(&mut viewer_vault, &id, &grant).unwrap(),
            ImportResult::Applied
        );
        assert_eq!(
            accept_grant(&mut viewer_vault, &id, &grant).unwrap(),
            ImportResult::AlreadyApplied
        );
        assert!(matches!(
            viewer_vault.load_viewer(&id).unwrap().visible_lines()[0],
            crate::VisibleLine::Private { position: 1 }
        ));
        let second_path = directory.path().join("grant-copy.slines");
        retry_export(&mut source_vault, &id, &operation_id, Some(&second_path)).unwrap();
        assert_eq!(read_exchange(&second_path).unwrap(), grant);
    }
    #[test]
    fn v14_v15_cancelled_request_cannot_be_reexported_or_answered() {
        let _serial = crate::vault::TEST_LOCK.lock().unwrap();
        let directory = directory();
        let mut origin = Vault::create(
            &directory.path().join("source.db"),
            Mode::Source,
            phrase(),
            phrase(),
        )
        .unwrap();
        let mut viewer = Vault::create(
            &directory.path().join("viewer.db"),
            Mode::Viewer,
            phrase(),
            phrase(),
        )
        .unwrap();
        let draft = source();
        let preview = draft.preview_initial(&[3]).unwrap();
        let initial = directory.path().join("initial.slines");
        commit_initial(&mut origin, draft, preview, Some(&initial), false).unwrap();
        let id = accept_initial(&mut viewer, &read_exchange(&initial).unwrap()).unwrap();
        let request_path = directory.path().join("request.slines");
        let result = make_request(&mut viewer, &id, 1, Some(&request_path)).unwrap();
        let ExportResult::Written { operation_id, .. } = result else {
            panic!("Petición escrita");
        };
        let preview = origin
            .load_source(&id)
            .unwrap()
            .preview_request(&read_exchange(&request_path).unwrap())
            .unwrap();
        assert_eq!(
            decide_request(&mut origin, &id, preview, false, None, false).unwrap(),
            ExportResult::Denied
        );
        let mut case = viewer.load_viewer(&id).unwrap();
        case.cancel_request(1).unwrap();
        viewer.save_viewer(&case).unwrap();
        let copy = directory.path().join("copy.slines");
        assert!(retry_export(&mut viewer, &id, &operation_id, Some(&copy)).is_err());
        assert!(!copy.exists());
        assert_eq!(
            std::fs::read_dir(directory.path())
                .unwrap()
                .filter_map(Result::ok)
                .filter(|e| e.path().extension().is_some_and(|e| e == "slines"))
                .count(),
            2
        );
    }

    #[test]
    fn imp_input_single_descriptor_regular_files_and_limits() {
        let _serial = crate::vault::TEST_LOCK.lock().unwrap();
        let directory = directory();
        let path = directory.path().join("conversation.TXT");
        let original = include_bytes!("../../../examples/whatsapp/ios.txt");
        std::fs::write(&path, original).unwrap();
        let mut session = read_transcript(&path).unwrap();
        assert_eq!(session.review_range(2, 4).unwrap().rows().len(), 3);
        assert_eq!(std::fs::read(&path).unwrap(), original);
        assert!(matches!(
            read_exchange(directory.path()),
            Err(AppError::Input)
        ));
        assert_eq!(
            read_bounded(&path, 3),
            Err(AppError::Protocol(Error::Limit))
        );
        let zip = directory.path().join("conversation.zip");
        std::fs::write(&zip, original).unwrap();
        assert!(matches!(read_transcript(&zip), Err(AppError::Input)));
        #[cfg(unix)]
        {
            let link = directory.path().join("link.TXT");
            std::os::unix::fs::symlink(&path, &link).unwrap();
            assert!(matches!(read_exchange(&link), Err(AppError::Input)));
            assert!(matches!(
                read_exchange(Path::new("/dev/null")),
                Err(AppError::Input)
            ));
        }
    }
}
