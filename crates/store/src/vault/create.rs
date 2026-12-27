//! El archivo de un almacén que se está creando: la marca que lo acompaña
//! hasta que queda terminado, lo que se retira si no llega a estarlo y lo
//! que se hace con lo que dejó una creación interrumpida.
use super::{Failure, LOG_TARGET, Mode, VaultError, error::io_code};
use std::{
    fs::OpenOptions,
    io::ErrorKind,
    path::{Path, PathBuf},
};

/// Extensión de la marca que acompaña a un almacén mientras se crea.
const UNFINISHED_EXTENSION: &str = "unfinished";
/// Lo que SQLite añade al nombre del almacén para su diario.
const JOURNAL_SUFFIX: &str = "-journal";

/// Marca de un almacén que se está creando: un archivo vacío que existe
/// desde antes de crear el del almacén hasta que queda terminado. Si el
/// proceso muere a mitad, la marca sigue ahí y dice que lo que hay con el
/// nombre del almacén no llegó a serlo.
pub(super) fn unfinished_mark(store: &Path) -> PathBuf {
    store.with_added_extension(UNFINISHED_EXTENSION)
}

/// Hay un almacén terminado en `path`. Uno que una creación interrumpida
/// dejó a medias no lo es: se vuelve a crear. Lo que no se puede comprobar
/// (permiso denegado, una ruta que no se resuelve) no se da por ausente:
/// ofrecer crear un almacén donde quizá hay uno sería peor que ofrecer
/// abrirlo y decir que no se pudo.
pub(crate) fn store_exists(path: &Path) -> bool {
    let unfinished = unfinished_mark(path).try_exists().unwrap_or(false);
    path.try_exists().unwrap_or(true) && !unfinished
}

/// La creación del almacén de `mode` no pudo seguir por un fallo del disco.
pub(super) fn create_failed(
    mode: Mode,
    error: VaultError,
) -> impl FnOnce(std::io::Error) -> VaultError {
    move |cause| {
        Failure::Create {
            mode,
            error,
            kind: Some(cause.kind()),
        }
        .reported()
    }
}

/// Crea un archivo que no debe existir, reservado a su usuario.
fn create_private(path: &Path) -> std::io::Result<()> {
    let mut options = OpenOptions::new();
    options.read(true).write(true).create_new(true);
    #[cfg(unix)]
    crate::privacy::owner_only(&mut options);
    options.open(path).map(drop)
}

/// Retira un archivo; que ya no esté no es un fallo.
fn remove_if_present(path: &Path) -> std::io::Result<()> {
    match std::fs::remove_file(path) {
        Err(error) if error.kind() != ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

/// Hace duradero lo que se creó o retiró en la carpeta de `path`: sin esto,
/// tras un corte de corriente la marca podría faltar junto a un almacén a
/// medias, o reaparecer junto a uno terminado.
fn sync_folder(path: &Path) -> std::io::Result<()> {
    #[cfg(unix)]
    if let Some(parent) = path.parent() {
        std::fs::File::open(parent)?.sync_all()?;
    }
    #[cfg(not(unix))]
    let _ = path;
    Ok(())
}

/// Almacén que esta creación está dejando en el disco y que todavía no lo
/// es: su archivo y la marca que lo dice. Si la creación no llega a terminar,
/// el archivo se retira al soltarlo, y después la marca: un archivo a medias
/// haría creer que el almacén existe, no se podría abrir y ya no dejaría
/// crearlo. Si el proceso muere antes, queda la marca.
pub(super) struct Unfinished<'a> {
    path: &'a Path,
    mark: PathBuf,
    finished: bool,
}
impl<'a> Unfinished<'a> {
    fn new(path: &'a Path, mark: PathBuf) -> Self {
        Self {
            path,
            mark,
            finished: false,
        }
    }
    /// El almacén quedó creado: se retira la marca y el archivo se conserva.
    /// Si la marca no se puede retirar la creación no ha terminado, porque
    /// con ella el almacén seguiría pasando por uno a medias.
    pub(super) fn finish(&mut self) -> std::io::Result<()> {
        std::fs::remove_file(&self.mark)?;
        sync_folder(&self.mark)?;
        self.finished = true;
        Ok(())
    }
}
impl Drop for Unfinished<'_> {
    fn drop(&mut self) {
        if self.finished {
            return;
        }
        // La marca solo se retira si el archivo ya no está: mientras quede
        // algo con el nombre del almacén, debe seguir constando que no lo es.
        let removed = remove_if_present(self.path).and_then(|()| remove_if_present(&self.mark));
        if let Err(error) = removed {
            tracing::error!(
                target: LOG_TARGET,
                event_name = "vault.create_rollback_failed",
                error_code = VaultError::Open.code(),
                error_type = io_code(&error).as_str(),
                "No se pudo retirar el archivo de un almacén que no llegó a crearse"
            );
        }
    }
}

/// Un almacén terminado ocupa `path`: no se crea otro encima.
pub(super) fn refuse_existing(path: &Path, mode: Mode) -> Result<(), VaultError> {
    let taken = std::fs::symlink_metadata(path).is_ok();
    if taken && std::fs::symlink_metadata(unfinished_mark(path)).is_err() {
        return Err(create_failed(mode, VaultError::Exists)(
            ErrorKind::AlreadyExists.into(),
        ));
    }
    Ok(())
}

/// Crea el archivo del almacén sin sustituir nunca uno terminado, con el
/// bloqueo de sesión ya tomado. Lo que dejó una creación interrumpida (la
/// marca, y quizá un archivo a medias y su diario) se retira antes: nadie
/// llegó a recibir ese almacén. Lo entrega como almacén sin terminar: si
/// quien llama no lo da por creado, desaparece.
pub(super) fn create_store_file(path: &Path, mode: Mode) -> Result<Unfinished<'_>, VaultError> {
    let failed = || create_failed(mode, VaultError::Open);
    refuse_existing(path, mode)?;
    let mark = unfinished_mark(path);
    if std::fs::symlink_metadata(&mark).is_ok() {
        let mut journal = path.as_os_str().to_owned();
        journal.push(JOURNAL_SUFFIX);
        remove_if_present(path).map_err(failed())?;
        remove_if_present(Path::new(&journal)).map_err(failed())?;
    } else {
        create_private(&mark).map_err(failed())?;
    }
    // Desde aquí la marca es de esta creación: se retira con ella.
    let unfinished = Unfinished::new(path, mark);
    #[cfg(windows)]
    crate::privacy::restrict(&unfinished.mark).map_err(|_| VaultError::Open)?;
    sync_folder(path).map_err(failed())?;
    create_private(path).map_err(|error| {
        let refused = if error.kind() == ErrorKind::AlreadyExists {
            VaultError::Exists
        } else {
            VaultError::Open
        };
        create_failed(mode, refused)(error)
    })?;
    #[cfg(windows)]
    crate::privacy::restrict(path).map_err(|_| VaultError::Open)?;
    Ok(unfinished)
}

#[cfg(test)]
mod tests;
