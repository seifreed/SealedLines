//! Destrucción de un almacén y de todo lo que lo acompaña. Nada que se pueda
//! evitar la impide: solo otra sesión con el almacén abierto la detiene, y lo
//! demás se anota y se sigue destruyendo lo que se pueda.
use crate::vault::{self, VaultError};
use std::{
    fs::{File, OpenOptions},
    io::{ErrorKind, Write},
    path::{Path, PathBuf},
};

/// Bloque de ceros con el que se sobrescribe un archivo antes de eliminarlo.
const WIPE_BLOCK_BYTES: usize = 64 * 1024;
/// Lo que SQLite y el almacén añaden al nombre del almacén para sus archivos
/// de acompañamiento. Solo se usa si la carpeta no se deja listar.
const COMPANION_SUFFIXES: [&str; 6] =
    ["-journal", "-wal", "-shm", ".lock", ".guard", ".unfinished"];

fn wipe_failed(step: &'static str, kind: Option<ErrorKind>) {
    // El borrado es del almacén, lo pida la persona o lo provoque la frase
    // de coacción: el componente del evento no dice cuál de los dos.
    tracing::warn!(
        target: vault::LOG_TARGET,
        event_name = "vault.wipe_failed",
        step,
        error_code = VaultError::Wipe.code(),
        error_type = kind.map(tracing::field::debug),
        "Un paso del borrado del almacén no se completó"
    );
}

fn overwrite(path: &Path) -> std::io::Result<()> {
    let mut options = OpenOptions::new();
    options.write(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(libc::O_NOFOLLOW);
    }
    let mut file = options.open(path)?;
    let mut remaining = file.metadata()?.len();
    let zeros = [0u8; WIPE_BLOCK_BYTES];
    // Desde el principio: la sal de SQLCipher está en los primeros 16 bytes.
    while remaining > 0 {
        let chunk = usize::try_from(remaining).map_or(zeros.len(), |left| left.min(zeros.len()));
        // `chunk` nunca supera el bloque: se acaba de acotar con él.
        file.write_all(zeros.get(..chunk).unwrap_or(&zeros))?;
        remaining = remaining.saturating_sub(u64::try_from(chunk).unwrap_or(u64::MAX));
    }
    file.sync_all()
}

/// Destruye un almacén y todo lo que lo acompaña (diario, WAL, memoria
/// compartida, bloqueo, registro de guarda y temporales): sobrescribe cada
/// archivo, lo sincroniza y lo elimina. Primero el almacén, cuya cabecera
/// contiene la sal sin la que nada se descifra.
///
/// `Ok` significa que no queda nada con el nombre del almacén, y que se
/// pudo comprobar. `WipeResidue`, que lo que queda se sobrescribió o no es
/// suyo. `Wipe`, que puede quedar material sin destruir: también cuando la
/// carpeta no se dejó mirar, porque un borrado que no pudo comprobar nada no
/// es un éxito. Solo si otra sesión tiene abierto el almacén no se toca nada
/// (`Locked`): ningún otro fallo del bloqueo, ni una carpeta que no se deja
/// listar, impide destruir lo que se pueda.
pub(crate) fn destroy_store(store: &Path) -> Result<(), VaultError> {
    let Some(family) = StoreFiles::of(store) else {
        wipe_failed("path", None);
        return Err(VaultError::Wipe);
    };
    let listed = match family.list() {
        // Sin carpeta de datos no hay nada que borrar.
        Err(error) if is_absent(&error) => return Ok(()),
        Err(error) => {
            wipe_failed("enumerate", Some(error.kind()));
            family.known()
        }
        Ok(listed) => listed,
    };
    destroy_found(&family, listed, || family.list())
}

/// Destruye lo que `listed` dice que hay del almacén. `again` vuelve a mirar
/// la carpeta una vez tomado el bloqueo, que puede haber creado su archivo.
fn destroy_found(
    family: &StoreFiles<'_>,
    listed: Found,
    again: impl FnOnce() -> std::io::Result<Found>,
) -> Result<(), VaultError> {
    if listed.is_empty() {
        listed.report_unread();
        return listed.nothing_found();
    }
    let lock = session_lock(family.store)?;
    let found = listed.looked_again(again());
    found.report_unread();
    let mut left = Left::default();
    for file in found.files_store_first(family.store) {
        left.note(destroy_file(file));
    }
    for folder in &found.folders {
        left.note(remove_empty_folder(folder));
    }
    drop(lock);
    #[cfg(unix)]
    if let Err(error) = File::open(family.parent).and_then(|directory| directory.sync_all()) {
        wipe_failed("dir_sync", Some(error.kind()));
    }
    left.outcome(found.complete)
}

/// El sistema dice que ahí no hay nada: falta el archivo o la carpeta, o un
/// tramo de la ruta es un archivo y dentro no puede haber nada. Cualquier
/// otro fallo (permiso denegado, un enlace que no se resuelve) no dice que
/// no exista: dice que no se pudo mirar.
fn is_absent(error: &std::io::Error) -> bool {
    matches!(error.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory)
}

/// El bloqueo de sesión del almacén que se va a destruir, si se deja tomar.
/// Que otra sesión lo retenga es el único motivo para no tocar nada; con
/// cualquier otro estorbo (una carpeta o un enlace en su sitio, un archivo
/// que no se abre) se anota el paso y el borrado sigue sin él, porque dejar
/// intacto el almacén sería peor que destruirlo sin exclusión.
fn session_lock(store: &Path) -> Result<Option<File>, VaultError> {
    match vault::take_lock(store) {
        Ok(lock) => Ok(Some(lock)),
        Err(refusal) if refusal.is_held() => Err(refusal.reported()),
        Err(_) => {
            wipe_failed("lock", None);
            Ok(None)
        }
    }
}

/// Lo que hay en la carpeta con el nombre del almacén.
struct Found {
    /// Archivos y enlaces: se sobrescriben y se eliminan.
    files: Vec<PathBuf>,
    /// Carpetas con uno de sus nombres: no son del almacén, pero una vacía
    /// se retira para que no estorbe al siguiente.
    folders: Vec<PathBuf>,
    /// La carpeta se pudo recorrer entera.
    complete: bool,
    /// Por qué no se dejó leer cada entrada que quedó sin mirar.
    unread: Vec<ErrorKind>,
}
impl Found {
    /// Lo que vale tras mirar la carpeta por segunda vez. Si esta vez no se
    /// dejó listar, se sigue con lo que se vio la primera, pero ya no se
    /// puede dar por completo: no consta lo que haya aparecido después.
    fn looked_again(self, again: std::io::Result<Self>) -> Self {
        match again {
            Ok(found) => found,
            Err(error) => {
                wipe_failed("enumerate", Some(error.kind()));
                Self {
                    complete: false,
                    ..self
                }
            }
        }
    }
    /// Deja constancia de las entradas que no se dejaron leer: por ellas el
    /// borrado no puede darse por completo.
    fn report_unread(&self) {
        for kind in &self.unread {
            wipe_failed("entry", Some(*kind));
        }
    }
    fn is_empty(&self) -> bool {
        self.files.is_empty() && self.folders.is_empty()
    }
    /// Los archivos en el orden en que se destruyen, el almacén el primero:
    /// su cabecera contiene la sal, y es lo primero que debe quedar
    /// destruido si el borrado se corta.
    fn files_store_first(&self, store: &Path) -> Vec<&PathBuf> {
        let mut files: Vec<&PathBuf> = self.files.iter().collect();
        files.sort_by_key(|path| path.as_path() != store);
        files
    }
    /// Resultado de no haber encontrado nada: un éxito solo si la carpeta
    /// se recorrió entera. Si no, no se sabe qué no se vio.
    fn nothing_found(&self) -> Result<(), VaultError> {
        if self.complete {
            Ok(())
        } else {
            Err(VaultError::Wipe)
        }
    }
}

/// Una entrada de la carpeta de datos tal como la da el sistema.
struct Listed {
    name: std::ffi::OsString,
    path: PathBuf,
    /// Es una carpeta, o por qué no se pudo saber.
    is_folder: std::io::Result<bool>,
}

/// El almacén y los archivos que lo acompañan: todos empiezan por su nombre.
struct StoreFiles<'a> {
    store: &'a Path,
    parent: &'a Path,
    name: &'a str,
}
impl<'a> StoreFiles<'a> {
    fn of(store: &'a Path) -> Option<Self> {
        Some(Self {
            store,
            parent: store.parent()?,
            name: store.file_name()?.to_str()?,
        })
    }

    /// Lo que la carpeta tiene con el nombre del almacén. Una entrada que no
    /// se deja leer no detiene el recorrido: lo deja incompleto.
    fn list(&self) -> std::io::Result<Found> {
        let entries = std::fs::read_dir(self.parent)?;
        Ok(self.gather(entries.map(|entry| {
            entry.map(|entry| Listed {
                name: entry.file_name(),
                path: entry.path(),
                is_folder: entry.file_type().map(|kind| kind.is_dir()),
            })
        })))
    }

    /// Reparte las entradas de la carpeta que llevan el nombre del almacén.
    fn gather(&self, entries: impl Iterator<Item = std::io::Result<Listed>>) -> Found {
        let mut found = Found {
            files: Vec::new(),
            folders: Vec::new(),
            complete: true,
            unread: Vec::new(),
        };
        for entry in entries {
            let entry = match entry {
                Ok(entry) => entry,
                Err(error) => {
                    found.complete = false;
                    found.unread.push(error.kind());
                    continue;
                }
            };
            if !entry
                .name
                .to_str()
                .is_some_and(|n| n.starts_with(self.name))
            {
                continue;
            }
            match entry.is_folder {
                Ok(true) => found.folders.push(entry.path),
                Ok(false) => found.files.push(entry.path),
                // Sin saber qué es, se trata como archivo: si no lo es, su
                // eliminación falla y queda anotada.
                Err(error) => {
                    found.complete = false;
                    found.unread.push(error.kind());
                    found.files.push(entry.path);
                }
            }
        }
        found
    }

    /// Los archivos del almacén que se conocen por su nombre, para cuando la
    /// carpeta no se deja listar. Los temporales quedan fuera: el recorrido
    /// es incompleto. Un nombre por el que no se puede preguntar cuenta como
    /// presente: se intenta destruir y, si no se deja, consta que queda.
    fn known(&self) -> Found {
        let companions = COMPANION_SUFFIXES.iter().map(|suffix| {
            let mut name = self.store.as_os_str().to_owned();
            name.push(suffix);
            PathBuf::from(name)
        });
        let mut found = Found {
            files: Vec::new(),
            folders: Vec::new(),
            complete: false,
            unread: Vec::new(),
        };
        for path in std::iter::once(self.store.to_owned()).chain(companions) {
            // Sin seguir enlaces: uno hacia una carpeta se retira como
            // archivo, igual que al listar.
            match std::fs::symlink_metadata(&path) {
                Ok(metadata) if metadata.file_type().is_dir() => found.folders.push(path),
                Ok(_) => found.files.push(path),
                Err(error) if is_absent(&error) => {}
                Err(error) => {
                    wipe_failed("inspect", Some(error.kind()));
                    found.files.push(path);
                }
            }
        }
        found
    }
}

/// Lo que queda de un archivo después de intentar destruirlo.
enum Remnant {
    /// El archivo ya no existe.
    Gone,
    /// Sigue en la carpeta, pero su contenido se sobrescribió o no es del
    /// almacén.
    Overwritten,
    /// Sigue en la carpeta con contenido que puede abrirse.
    Live,
}

/// Lo que va quedando en la carpeta mientras se destruye.
#[derive(Default)]
struct Left {
    /// Queda algo que ya no se abre.
    residue: bool,
    /// Queda contenido que puede abrirse.
    live: bool,
}
impl Left {
    fn note(&mut self, remnant: Remnant) {
        match remnant {
            Remnant::Gone => {}
            Remnant::Overwritten => self.residue = true,
            // Con contenido que se abre ya no importa si además hay restos.
            Remnant::Live => self.live = true,
        }
    }
    /// Resultado del borrado. Un recorrido incompleto cuenta como material
    /// que puede quedar: no se sabe qué no se vio.
    fn outcome(&self, complete: bool) -> Result<(), VaultError> {
        if self.live || !complete {
            Err(VaultError::Wipe)
        } else if self.residue {
            Err(VaultError::WipeResidue)
        } else {
            Ok(())
        }
    }
}

/// Sobrescribe, sincroniza y elimina un archivo, en ese orden.
fn destroy_file(file: &Path) -> Remnant {
    let overwritten = match std::fs::symlink_metadata(file) {
        Ok(metadata) if metadata.file_type().is_file() => overwrite(file)
            .inspect_err(|error| wipe_failed("overwrite", Some(error.kind())))
            .is_ok(),
        // Un enlace se retira sin seguirlo: su destino no es del almacén.
        Ok(_) => true,
        // Sin saber qué es no se da por sobrescrito: si tampoco se deja
        // eliminar, puede quedar contenido que se abra.
        Err(_) => false,
    };
    match std::fs::remove_file(file) {
        Ok(()) => Remnant::Gone,
        Err(error) if error.kind() == ErrorKind::NotFound => Remnant::Gone,
        Err(error) => {
            wipe_failed("remove", Some(error.kind()));
            if overwritten {
                Remnant::Overwritten
            } else {
                Remnant::Live
            }
        }
    }
}

/// Retira una carpeta que ocupa uno de los nombres del almacén, solo si está
/// vacía: lo que contenga es ajeno y no se toca.
fn remove_empty_folder(folder: &Path) -> Remnant {
    match std::fs::remove_dir(folder) {
        Ok(()) => Remnant::Gone,
        Err(error) if error.kind() == ErrorKind::NotFound => Remnant::Gone,
        Err(error) => {
            wipe_failed("remove", Some(error.kind()));
            Remnant::Overwritten
        }
    }
}

#[cfg(test)]
mod tests;
