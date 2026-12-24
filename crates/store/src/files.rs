//! Archivos de intercambio en disco: lectura acotada sin seguir enlaces y
//! escritura atómica que nunca sustituye un archivo existente.
use sealedlines_app::ports::{ExchangeFiles, ReadFailure, ReadStep, WriteFailure, WriteStep};
use std::{
    io::{Read, Write},
    path::Path,
};

/// Sistema de archivos del equipo.
pub struct DiskFiles;

impl ExchangeFiles for DiskFiles {
    fn read(&self, path: &Path, limit: usize) -> Result<Vec<u8>, ReadFailure> {
        let failed = |step: ReadStep| {
            move |error: std::io::Error| ReadFailure {
                step,
                kind: Some(error.kind()),
            }
        };
        let mut options = std::fs::OpenOptions::new();
        options.read(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK);
        }
        let file = options.open(path).map_err(failed(ReadStep::Open))?;
        if !file
            .metadata()
            .map_err(failed(ReadStep::Metadata))?
            .is_file()
        {
            return Err(ReadFailure {
                step: ReadStep::NotRegular,
                kind: None,
            });
        }
        // Un byte de más basta para saber que el archivo supera el límite.
        let window = u64::try_from(limit).map_or(u64::MAX, |limit| limit.saturating_add(1));
        let mut bytes = Vec::new();
        file.take(window)
            .read_to_end(&mut bytes)
            .map_err(failed(ReadStep::Read))?;
        if bytes.len() > limit {
            return Err(ReadFailure {
                step: ReadStep::Limit,
                kind: None,
            });
        }
        Ok(bytes)
    }

    fn write_new(&self, path: &Path, bytes: &[u8]) -> Result<(), WriteFailure> {
        let failed = |step: WriteStep| {
            move |error: std::io::Error| WriteFailure {
                step,
                kind: error.kind(),
            }
        };
        let parent = path.parent().ok_or(WriteFailure {
            step: WriteStep::Prepare,
            kind: std::io::ErrorKind::InvalidInput,
        })?;
        let mut temporary =
            tempfile::NamedTempFile::new_in(parent).map_err(failed(WriteStep::Prepare))?;
        temporary
            .write_all(bytes)
            .map_err(failed(WriteStep::Write))?;
        temporary
            .as_file()
            .sync_all()
            .map_err(failed(WriteStep::Confirm))?;
        #[cfg(not(windows))]
        {
            temporary
                .persist_noclobber(path)
                .map_err(|error| failed(WriteStep::Publish)(error.error))?;
            std::fs::File::open(parent)
                .and_then(|directory| directory.sync_all())
                .map_err(failed(WriteStep::Confirm))
        }
        #[cfg(windows)]
        {
            let temporary = temporary.into_temp_path();
            move_without_replacing(&temporary, path).map_err(failed(WriteStep::Publish))
        }
    }
}

/// Renombra dentro del mismo volumen sin sustituir el destino y con
/// confirmación de escritura nativa.
#[cfg(windows)]
fn move_without_replacing(from: &Path, to: &Path) -> std::io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::{MOVEFILE_WRITE_THROUGH, MoveFileExW};
    let wide = |path: &Path| -> std::io::Result<Vec<u16>> {
        let mut text: Vec<u16> = path.as_os_str().encode_wide().collect();
        if text.contains(&0) {
            return Err(std::io::ErrorKind::InvalidInput.into());
        }
        text.push(0);
        Ok(text)
    };
    let from = wide(from)?;
    let to = wide(to)?;
    // SAFETY: `from` y `to` son cadenas UTF-16 terminadas en cero, sin ceros
    // intermedios, que siguen vivas durante la llamada; la función solo las lee.
    // Sin `MOVEFILE_REPLACE_EXISTING`, un destino existente hace fallar la llamada.
    if unsafe { MoveFileExW(from.as_ptr(), to.as_ptr(), MOVEFILE_WRITE_THROUGH) } == 0 {
        return Err(std::io::Error::last_os_error());
    }
    Ok(())
}
