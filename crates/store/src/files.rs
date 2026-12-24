//! Archivos de intercambio en disco: lectura acotada sin seguir enlaces y
//! escritura que nunca sustituye un archivo existente, atómica donde el
//! volumen lo permite.
use sealedlines_app::ports::{ExchangeFiles, ReadFailure, ReadStep, WriteFailure, WriteStep};
use std::{
    io::{ErrorKind, Read, Write},
    path::Path,
};

/// Sistema de archivos del equipo.
pub struct DiskFiles;

impl ExchangeFiles for DiskFiles {
    fn read(&self, path: &Path, limit: usize) -> Result<Vec<u8>, ReadFailure> {
        let file = open_without_following(path)?;
        if !file
            .metadata()
            .map_err(read_failed(ReadStep::Metadata))?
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
            .map_err(read_failed(ReadStep::Read))?;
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

    fn is_taken(&self, path: &Path) -> bool {
        // Sin seguir enlaces: uno roto también ocupa el nombre.
        std::fs::symlink_metadata(path).is_ok()
    }
}

/// Un fallo de lectura en `step`, con el tipo del error de E/S.
fn read_failed(step: ReadStep) -> impl FnOnce(std::io::Error) -> ReadFailure {
    move |error| ReadFailure {
        step,
        kind: Some(error.kind()),
    }
}

/// Abre `path` para leerlo sin seguir un enlace que ocupe ese nombre: el
/// propio sistema rechaza la apertura.
#[cfg(unix)]
fn open_without_following(path: &Path) -> Result<std::fs::File, ReadFailure> {
    use std::os::unix::fs::OpenOptionsExt;
    std::fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(path)
        .map_err(read_failed(ReadStep::Open))
}

/// Abre `path` para leerlo sin seguir un enlace que ocupe ese nombre.
///
/// Windows no tiene una apertura que falle ante un enlace, así que se hace
/// en dos pasos. Primero se abre el nombre sin resolverlo
/// (`FILE_FLAG_OPEN_REPARSE_POINT`): si es un enlace simbólico o un punto de
/// unión, se rechaza. Después se abre de la forma corriente, que es la que
/// entrega el contenido verdadero de los archivos que el sistema guarda de
/// otro modo (marcadores de la nube, compresión), y se comprueba que las dos
/// aperturas dan con el mismo archivo: si alguien cambió el nombre por un
/// enlace entre una y otra, no coinciden y se rechaza. El archivo que se lee
/// es, por tanto, el que tenía ese nombre y no era un enlace.
#[cfg(windows)]
fn open_without_following(path: &Path) -> Result<std::fs::File, ReadFailure> {
    use std::os::windows::fs::OpenOptionsExt;
    use windows_sys::Win32::Storage::FileSystem::FILE_FLAG_OPEN_REPARSE_POINT;
    let not_regular = ReadFailure {
        step: ReadStep::NotRegular,
        kind: None,
    };
    let named = std::fs::OpenOptions::new()
        .read(true)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)
        .map_err(read_failed(ReadStep::Open))?;
    let is_link = named
        .metadata()
        .map_err(read_failed(ReadStep::Metadata))?
        .file_type()
        .is_symlink();
    if is_link {
        return Err(not_regular);
    }
    let file = std::fs::File::open(path).map_err(read_failed(ReadStep::Open))?;
    let same = identity(&named).map_err(read_failed(ReadStep::Metadata))?
        == identity(&file).map_err(read_failed(ReadStep::Metadata))?;
    if same { Ok(file) } else { Err(not_regular) }
}

/// Volumen e índice del archivo que hay tras un manejador abierto: dos
/// manejadores con la misma identidad son del mismo archivo.
#[cfg(windows)]
fn identity(file: &std::fs::File) -> std::io::Result<(u32, u32, u32)> {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::Storage::FileSystem::{
        BY_HANDLE_FILE_INFORMATION, GetFileInformationByHandle,
    };
    let mut information = BY_HANDLE_FILE_INFORMATION::default();
    // SAFETY: el manejador es el de `file`, que sigue abierto durante la
    // llamada, e `information` es una estructura propia del tamaño que la
    // función espera, en la que solo escribe.
    if unsafe { GetFileInformationByHandle(file.as_raw_handle(), &raw mut information) } == 0 {
        return Err(std::io::Error::last_os_error());
    }
    Ok((
        information.dwVolumeSerialNumber,
        information.nFileIndexHigh,
        information.nFileIndexLow,
    ))
}

/// Abre `path` para leerlo en un sistema sin enlaces que seguir.
#[cfg(not(any(unix, windows)))]
fn open_without_following(path: &Path) -> Result<std::fs::File, ReadFailure> {
    std::fs::File::open(path).map_err(read_failed(ReadStep::Open))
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

/// El volumen no sabe dar un nombre sin sustituir otro. Lo dice de dos
/// formas, según por dónde lo intente la biblioteca:
///
/// - `Unsupported`: el renombrado exclusivo no existe en ese sistema de
///   archivos (exFAT en macOS).
/// - `PermissionDenied`: donde el renombrado exclusivo no existe, la
///   biblioteca prueba con un enlace duro, y `link(2)` responde `EPERM`
///   cuando el sistema de archivos no admite enlaces (FUSE, exFAT o FAT en
///   Linux). No es falta de permiso sobre la carpeta: el temporario ya se
///   creó en ella. Y si lo fuera, crear el archivo en su sitio fallaría con
///   el mismo error, sin sustituir nada.
#[cfg(not(windows))]
fn cannot_rename_exclusively(error: &std::io::Error) -> bool {
    matches!(
        error.kind(),
        ErrorKind::Unsupported | ErrorKind::PermissionDenied
    )
}

/// Publica el archivo en `path` sin sustituir nunca otro. Lo normal es
/// renombrar el temporario, que es atómico. Hay volúmenes que no saben
/// renombrar sin sustituir (la memoria USB con la que se intercambian estos
/// archivos): en ellos el archivo se crea directamente en su sitio, de forma
/// exclusiva.
#[cfg(not(windows))]
fn publish(
    temporary: tempfile::NamedTempFile,
    path: &Path,
    bytes: &[u8],
    rename: impl FnOnce(tempfile::NamedTempFile, &Path) -> std::io::Result<()>,
) -> Result<(), WriteFailure> {
    match rename(temporary, path) {
        Ok(()) => Ok(()),
        Err(error) if cannot_rename_exclusively(&error) => write_in_place(path, bytes),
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
///
/// El temporario nace marcado como tal (`FILE_ATTRIBUTE_TEMPORARY`) y el
/// renombrado conserva los atributos: antes de moverlo se le quita la marca,
/// porque lo que queda con el nombre definitivo es una entrega y no un
/// temporario. Marcada, los servicios que copian o sincronizan la carpeta
/// la pasarían por alto. Si la marca no se puede quitar no se publica nada.
///
/// Las dos rutas se pasan en su forma sin límite de longitud
/// ([`unbounded`]): tal cual, una de más de 260 caracteres haría fallar
/// estas dos llamadas aunque la biblioteca estándar sí creó el temporario.
#[cfg(windows)]
fn move_without_replacing(from: &Path, to: &Path) -> std::io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::{
        FILE_ATTRIBUTE_NORMAL, MOVEFILE_WRITE_THROUGH, MoveFileExW, SetFileAttributesW,
    };
    let wide = |path: &Path| -> std::io::Result<Vec<u16>> {
        let mut text: Vec<u16> = path.as_os_str().encode_wide().collect();
        if text.contains(&0) {
            return Err(ErrorKind::InvalidInput.into());
        }
        text.push(0);
        Ok(text)
    };
    let from = wide(&unbounded(from)?)?;
    let to = wide(&unbounded(to)?)?;
    // SAFETY: `from` es una cadena UTF-16 terminada en cero, sin ceros
    // intermedios, que sigue viva durante la llamada; la función solo la lee.
    if unsafe { SetFileAttributesW(from.as_ptr(), FILE_ATTRIBUTE_NORMAL) } == 0 {
        return Err(std::io::Error::last_os_error());
    }
    // SAFETY: `from` y `to` son cadenas UTF-16 terminadas en cero, sin ceros
    // intermedios, que siguen vivas durante la llamada; la función solo las lee.
    // Sin `MOVEFILE_REPLACE_EXISTING`, un destino existente hace fallar la llamada.
    if unsafe { MoveFileExW(from.as_ptr(), to.as_ptr(), MOVEFILE_WRITE_THROUGH) } == 0 {
        return Err(std::io::Error::last_os_error());
    }
    Ok(())
}

/// La ruta de un archivo en la forma que las API de Windows aceptan sin
/// límite de longitud (`\\?\…`). La obtiene el propio sistema al resolver la
/// carpeta, que existe: aquí no se compone ningún prefijo a mano. El nombre
/// del archivo se añade tal cual, porque puede no existir todavía.
#[cfg(windows)]
fn unbounded(path: &Path) -> std::io::Result<std::path::PathBuf> {
    let invalid = || std::io::Error::from(ErrorKind::InvalidInput);
    let name = path.file_name().ok_or_else(invalid)?;
    let parent = match path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent,
        _ => Path::new("."),
    };
    Ok(std::fs::canonicalize(parent)?.join(name))
}

#[cfg(test)]
mod tests;
