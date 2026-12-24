//! Archivos de intercambio en disco: lectura acotada sin seguir enlaces y
//! escritura atómica que nunca sustituye un archivo existente.
use sealedlines_app::ports::{ExchangeFiles, ReadFailure, ReadStep, WriteFailure, WriteStep};
use std::{
    io::{ErrorKind, Read, Write},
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
        let parent = path.parent().ok_or(WriteFailure {
            step: WriteStep::Prepare,
            kind: ErrorKind::InvalidInput,
        })?;
        let mut temporary =
            tempfile::NamedTempFile::new_in(parent).map_err(write_failed(WriteStep::Prepare))?;
        temporary
            .write_all(bytes)
            .map_err(write_failed(WriteStep::Write))?;
        temporary
            .as_file()
            .sync_all()
            .map_err(write_failed(WriteStep::Confirm))?;
        #[cfg(not(windows))]
        {
            publish(temporary, path, bytes, rename_without_replacing)?;
            std::fs::File::open(parent)
                .and_then(|directory| directory.sync_all())
                .map_err(write_failed(WriteStep::Confirm))
        }
        #[cfg(windows)]
        {
            let temporary = temporary.into_temp_path();
            move_without_replacing(&temporary, path).map_err(write_failed(WriteStep::Publish))
        }
    }
}

/// Un fallo de escritura en `step`, con el tipo del error de E/S.
fn write_failed(step: WriteStep) -> impl FnOnce(std::io::Error) -> WriteFailure {
    move |error| WriteFailure {
        step,
        kind: error.kind(),
    }
}

/// Da al temporario, ya escrito y sincronizado, su nombre definitivo sin
/// sustituir nunca otro archivo. Si falla, el temporario se retira.
#[cfg(not(windows))]
fn rename_without_replacing(
    temporary: tempfile::NamedTempFile,
    path: &Path,
) -> std::io::Result<()> {
    temporary
        .persist_noclobber(path)
        .map(|_| ())
        .map_err(|refused| refused.error)
}

/// Publica el archivo en `path` sin sustituir nunca otro. Lo normal es
/// renombrar el temporario, que es atómico. Hay volúmenes que no saben
/// renombrar sin sustituir (exFAT en macOS, la memoria USB con la que se
/// intercambian estos archivos): en ellos `rename` responde que no lo admite
/// y el archivo se crea directamente en su sitio, de forma exclusiva.
#[cfg(not(windows))]
fn publish(
    temporary: tempfile::NamedTempFile,
    path: &Path,
    bytes: &[u8],
    rename: impl FnOnce(tempfile::NamedTempFile, &Path) -> std::io::Result<()>,
) -> Result<(), WriteFailure> {
    match rename(temporary, path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == ErrorKind::Unsupported => write_in_place(path, bytes),
        Err(error) => Err(write_failed(WriteStep::Publish)(error)),
    }
}

/// Crea `path` de forma exclusiva y escribe en él los bytes. La creación
/// falla si ya hay algo con ese nombre, así que tampoco aquí se sustituye
/// nada; lo que se pierde frente al renombrado es la atomicidad: el archivo
/// existe antes de estar completo.
#[cfg(not(windows))]
fn write_in_place(path: &Path, bytes: &[u8]) -> Result<(), WriteFailure> {
    create_exclusive(path, |file| {
        file.write_all(bytes)
            .map_err(write_failed(WriteStep::Write))?;
        file.sync_all().map_err(write_failed(WriteStep::Confirm))
    })
}

/// Crea `path`, que no debe existir, y lo rellena con `fill`. Si rellenarlo
/// falla, lo retira: es el archivo que se acaba de crear aquí, y a medias no
/// debe quedar donde alguien lo tomaría por una entrega.
#[cfg(not(windows))]
fn create_exclusive(
    path: &Path,
    fill: impl FnOnce(&mut std::fs::File) -> Result<(), WriteFailure>,
) -> Result<(), WriteFailure> {
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    crate::privacy::owner_only(&mut options);
    let mut file = options
        .open(path)
        .map_err(write_failed(WriteStep::Publish))?;
    let filled = fill(&mut file);
    if filled.is_err() {
        drop(file);
        let _ = std::fs::remove_file(path);
    }
    filled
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
            return Err(ErrorKind::InvalidInput.into());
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

#[cfg(test)]
mod tests;
