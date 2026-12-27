//! Escritura de archivos de intercambio en volúmenes que no saben renombrar
//! sin sustituir (exFAT en macOS): se escribe igual y nunca se sustituye nada.
use super::*;

/// Variable con la carpeta de un volumen real sin renombrado exclusivo.
const VOLUME: &str = "SEALEDLINES_TEST_NOEXCL_DIR";
const BYTES: &[u8] = b"entrega sintetica";

/// Nombres de lo que hay en `directory`, sin los archivos ocultos que
/// algunos sistemas de archivos añaden por su cuenta.
fn names(directory: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(directory)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|name| !name.starts_with('.'))
        .collect();
    names.sort();
    names
}

/// Sobre un volumen exFAT real. Montar uno propio, por ejemplo en macOS:
/// `hdiutil create -size 10m -fs ExFAT -volname SLPRUEBA imagen.dmg`,
/// `hdiutil attach imagen.dmg`, y pasar la carpeta del volumen en
/// `SEALEDLINES_TEST_NOEXCL_DIR`.
#[test]
#[ignore = "necesita un volumen exFAT montado y su carpeta en SEALEDLINES_TEST_NOEXCL_DIR"]
fn exchange_file_is_written_once_on_a_real_volume_without_exclusive_rename() {
    let volume = std::env::var_os(VOLUME).expect("carpeta del volumen de prueba");
    let directory = tempfile::tempdir_in(volume).unwrap();
    let path = directory.path().join("entrega.slines");
    assert_eq!(DiskFiles.write_new(&path, BYTES), Ok(()));
    assert_eq!(std::fs::read(&path).unwrap(), BYTES);
    assert_eq!(names(directory.path()), ["entrega.slines"]);
    let again = DiskFiles.write_new(&path, b"otra entrega");
    assert_eq!(
        again,
        Err(WriteFailure {
            step: WriteStep::Publish,
            kind: std::io::ErrorKind::AlreadyExists,
        })
    );
    assert_eq!(std::fs::read(&path).unwrap(), BYTES);
    assert_eq!(names(directory.path()), ["entrega.slines"]);
}

/// Un temporario ya escrito en `directory`, como el que prepara `write_new`.
#[cfg(not(windows))]
fn written_temporary(directory: &Path) -> tempfile::NamedTempFile {
    let mut temporary = tempfile::NamedTempFile::new_in(directory).unwrap();
    temporary.write_all(BYTES).unwrap();
    temporary
}

/// Renombrado de un volumen que no sabe hacerlo sin sustituir.
#[cfg(not(windows))]
fn unsupported(_: tempfile::NamedTempFile, _: &Path) -> std::io::Result<()> {
    Err(ErrorKind::Unsupported.into())
}

/// Publica `BYTES` en `path` sobre un volumen sin renombrado exclusivo.
#[cfg(not(windows))]
fn publish_without_exclusive_rename(path: &Path) -> Result<(), WriteFailure> {
    let directory = path.parent().unwrap();
    publish(written_temporary(directory), path, BYTES, unsupported)
}

#[cfg(not(windows))]
#[test]
fn exchange_file_is_written_in_place_when_the_volume_cannot_rename_exclusively() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("entrega.slines");
    assert_eq!(publish_without_exclusive_rename(&path), Ok(()));
    assert_eq!(std::fs::read(&path).unwrap(), BYTES);
    // Ni el temporario ni nada más queda junto al archivo.
    assert_eq!(names(directory.path()), ["entrega.slines"]);
}

#[cfg(not(windows))]
#[test]
fn exchange_file_written_in_place_never_replaces_an_existing_one() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("entrega.slines");
    std::fs::write(&path, "archivo previo").unwrap();
    assert_eq!(
        publish_without_exclusive_rename(&path),
        Err(WriteFailure {
            step: WriteStep::Publish,
            kind: ErrorKind::AlreadyExists,
        })
    );
    assert_eq!(std::fs::read(&path).unwrap(), b"archivo previo");
    assert_eq!(names(directory.path()), ["entrega.slines"]);
}

/// Tampoco sigue un enlace que ocupe el nombre: su destino queda intacto.
#[cfg(unix)]
#[test]
fn exchange_file_written_in_place_does_not_follow_a_link() {
    let directory = tempfile::tempdir().unwrap();
    let target = directory.path().join("ajeno.txt");
    std::fs::write(&target, "contenido ajeno").unwrap();
    let path = directory.path().join("entrega.slines");
    std::os::unix::fs::symlink(&target, &path).unwrap();
    assert!(publish_without_exclusive_rename(&path).is_err());
    assert_eq!(std::fs::read(&target).unwrap(), b"contenido ajeno");
}

/// Solo se escribe en su sitio cuando el volumen dice que no sabe dar nombre
/// sin sustituir: cualquier otro fallo se devuelve tal cual, sin archivo.
#[cfg(not(windows))]
#[test]
fn exchange_file_is_not_written_in_place_after_any_other_rename_failure() {
    for kind in [
        ErrorKind::StorageFull,
        ErrorKind::ReadOnlyFilesystem,
        ErrorKind::NotFound,
        ErrorKind::Other,
    ] {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("entrega.slines");
        let failing = move |_: tempfile::NamedTempFile, _: &Path| Err(kind.into());
        assert_eq!(
            publish(written_temporary(directory.path()), &path, BYTES, failing),
            Err(WriteFailure {
                step: WriteStep::Publish,
                kind,
            })
        );
        assert!(names(directory.path()).is_empty(), "{kind:?}");
    }
}

/// Renombrado de un volumen sin renombrado exclusivo ni enlaces duros (FUSE,
/// exFAT en Linux): el enlace con el que la biblioteca lo suple responde
/// `EPERM`.
#[cfg(not(windows))]
fn links_unsupported(_: tempfile::NamedTempFile, _: &Path) -> std::io::Result<()> {
    Err(ErrorKind::PermissionDenied.into())
}

/// Auditoría 6, hallazgo 17: ese volumen también recibe el archivo, creado
/// en su sitio, y tampoco ahí se sustituye nada.
#[cfg(not(windows))]
#[test]
fn exchange_file_is_written_in_place_when_the_volume_has_no_hard_links() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("entrega.slines");
    let temporary = written_temporary(directory.path());
    assert_eq!(publish(temporary, &path, BYTES, links_unsupported), Ok(()));
    assert_eq!(std::fs::read(&path).unwrap(), BYTES);
    assert_eq!(names(directory.path()), ["entrega.slines"]);
    let again = written_temporary(directory.path());
    assert_eq!(
        publish(again, &path, b"otra entrega", links_unsupported),
        Err(WriteFailure {
            step: WriteStep::Publish,
            kind: ErrorKind::AlreadyExists,
        })
    );
    assert_eq!(std::fs::read(&path).unwrap(), BYTES);
}

/// Si tampoco se puede crear el archivo en su sitio, sigue siendo un fallo
/// de publicación, con el error de esa creación, y no queda nada escrito.
#[cfg(not(windows))]
#[test]
fn exchange_file_that_cannot_be_created_in_place_is_a_publish_failure() {
    let directory = tempfile::tempdir().unwrap();
    // El destino cuelga de algo que no es una carpeta: nada se puede crear.
    let blocker = directory.path().join("no-es-carpeta");
    std::fs::write(&blocker, "archivo previo").unwrap();
    let path = blocker.join("entrega.slines");
    let temporary = written_temporary(directory.path());
    let refused = publish(temporary, &path, BYTES, links_unsupported).unwrap_err();
    assert_eq!(refused.step, WriteStep::Publish);
    assert_eq!(names(directory.path()), ["no-es-carpeta"]);
    assert_eq!(std::fs::read(&blocker).unwrap(), b"archivo previo");
}

/// Lee un archivo regular y se niega a seguir un enlace que ocupe el nombre.
#[cfg(unix)]
#[test]
fn exchange_file_is_read_but_a_link_in_its_place_is_not_followed() {
    let directory = tempfile::tempdir().unwrap();
    let target = directory.path().join("entrega.slines");
    std::fs::write(&target, BYTES).unwrap();
    assert_eq!(DiskFiles.read(&target, BYTES.len()).unwrap(), BYTES);
    let link = directory.path().join("enlace.slines");
    std::os::unix::fs::symlink(&target, &link).unwrap();
    let refused = DiskFiles.read(&link, BYTES.len()).unwrap_err();
    assert_eq!(refused.step, ReadStep::Open);
}

/// Código de Windows para «falta el privilegio»: crear enlaces simbólicos lo
/// exige salvo en modo de desarrollador.
#[cfg(windows)]
const ERROR_PRIVILEGE_NOT_HELD: i32 = 1314;

/// Auditoría 6, hallazgo 8: en Windows tampoco se sigue un enlace simbólico
/// que ocupe el nombre, y un archivo regular se lee igual que siempre.
#[cfg(windows)]
#[test]
fn exchange_file_is_read_but_a_link_in_its_place_is_not_followed() {
    let directory = tempfile::tempdir().unwrap();
    let target = directory.path().join("entrega.slines");
    std::fs::write(&target, BYTES).unwrap();
    assert_eq!(DiskFiles.read(&target, BYTES.len()).unwrap(), BYTES);
    let link = directory.path().join("enlace.slines");
    match std::os::windows::fs::symlink_file(&target, &link) {
        Ok(()) => {}
        // Sin el privilegio no hay enlace con el que probar, y la mitad de
        // la prueba que da nombre a esta función queda sin ejecutar. En la
        // integración continua, cuyos ejecutores sí lo tienen, eso es un
        // fallo; en un equipo sin modo de desarrollador se dice y se sigue,
        // con la lectura del archivo regular ya comprobada arriba.
        Err(error) if error.raw_os_error() == Some(ERROR_PRIVILEGE_NOT_HELD) => {
            assert!(
                std::env::var_os("CI").is_none(),
                "el ejecutor no puede crear enlaces simbólicos: la prueba del enlace no se ejecutó"
            );
            eprintln!(
                "OMITIDO: sin privilegio para crear enlaces simbólicos, no se comprobó el enlace"
            );
            return;
        }
        Err(error) => panic!("No se pudo crear el enlace: {:?}", error.kind()),
    }
    let refused = DiskFiles.read(&link, BYTES.len()).unwrap_err();
    assert_eq!(refused.step, ReadStep::NotRegular);
    assert_eq!(std::fs::read(&target).unwrap(), BYTES);
}

/// Auditoría 6, hallazgo 3: el archivo publicado en Windows no conserva la
/// marca de temporario con la que nace, y sigue sin sustituir a otro.
#[cfg(windows)]
#[test]
fn exchange_file_written_on_windows_is_not_marked_temporary() {
    use std::os::windows::fs::MetadataExt;
    use windows_sys::Win32::Storage::FileSystem::FILE_ATTRIBUTE_TEMPORARY;
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("entrega.slines");
    assert_eq!(DiskFiles.write_new(&path, BYTES), Ok(()));
    assert_eq!(std::fs::read(&path).unwrap(), BYTES);
    let attributes = std::fs::metadata(&path).unwrap().file_attributes();
    assert_eq!(attributes & FILE_ATTRIBUTE_TEMPORARY, 0, "{attributes:#x}");
    assert_eq!(names(directory.path()), ["entrega.slines"]);
    let again = DiskFiles.write_new(&path, b"otra entrega");
    assert_eq!(
        again,
        Err(WriteFailure {
            step: WriteStep::Publish,
            kind: ErrorKind::AlreadyExists,
        })
    );
    assert_eq!(std::fs::read(&path).unwrap(), BYTES);
    assert_eq!(names(directory.path()), ["entrega.slines"]);
}

/// Si el archivo creado en su sitio no se puede terminar, se retira.
#[cfg(not(windows))]
#[test]
fn exchange_file_left_half_written_in_place_is_removed() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("entrega.slines");
    let full = WriteFailure {
        step: WriteStep::Write,
        kind: ErrorKind::StorageFull,
    };
    let half_written = create_exclusive(&path, |file| {
        file.write_all(b"entrega a med").unwrap();
        Err(full)
    });
    assert_eq!(half_written, Err(full));
    assert!(names(directory.path()).is_empty());
}

/// Auditoría 8, menor 16: un destino de más de 260 caracteres. La biblioteca
/// estándar crea ahí el temporario, y las dos llamadas nativas que lo
/// publican reciben la ruta en su forma sin límite: se escribe igual, y
/// tampoco aquí se sustituye nada.
#[cfg(windows)]
#[test]
fn exchange_file_is_written_once_under_a_path_longer_than_the_classic_limit() {
    /// Longitud a partir de la cual las API clásicas de Windows rechazan una ruta.
    const CLASSIC_LIMIT: usize = 260;
    let directory = tempfile::tempdir().unwrap();
    let mut deep = directory.path().to_path_buf();
    while deep.as_os_str().len() <= CLASSIC_LIMIT {
        deep.push("carpeta-ficticia-de-nombre-largo-para-la-prueba");
    }
    std::fs::create_dir_all(&deep).unwrap();
    let path = deep.join("entrega.slines");
    assert_eq!(DiskFiles.write_new(&path, BYTES), Ok(()));
    assert_eq!(std::fs::read(&path).unwrap(), BYTES);
    assert_eq!(names(&deep), ["entrega.slines"]);
    let again = DiskFiles.write_new(&path, b"otra entrega");
    assert_eq!(
        again,
        Err(WriteFailure {
            step: WriteStep::Publish,
            kind: std::io::ErrorKind::AlreadyExists,
        })
    );
    assert_eq!(std::fs::read(&path).unwrap(), BYTES);
    assert_eq!(names(&deep), ["entrega.slines"]);
}

/// Un nombre está ocupado por lo que sea que lo tenga: un archivo, una
/// carpeta o un enlace roto, que no se sigue. Libre es solo el que no existe.
#[test]
fn name_is_taken_by_a_file_or_a_folder_and_free_when_nothing_has_it() {
    let directory = tempfile::tempdir().unwrap();
    let file = directory.path().join("entrega.slines");
    std::fs::write(&file, BYTES).unwrap();
    assert!(DiskFiles.is_taken(&file));
    assert!(DiskFiles.is_taken(directory.path()));
    assert!(!DiskFiles.is_taken(&directory.path().join("libre.slines")));
    assert!(!DiskFiles.is_taken(&file.join("debajo.slines")));
}

#[cfg(unix)]
#[test]
fn name_is_taken_by_a_broken_link() {
    let directory = tempfile::tempdir().unwrap();
    let link = directory.path().join("enlace.slines");
    std::os::unix::fs::symlink(directory.path().join("ausente"), &link).unwrap();
    assert!(!link.exists());
    assert!(DiskFiles.is_taken(&link));
}

/// El archivo de intercambio nace reservado a su usuario por los dos
/// caminos: renombrando el temporario y creándolo en su sitio.
#[cfg(unix)]
#[test]
fn exchange_file_is_published_private_by_rename_and_in_place() {
    use std::os::unix::fs::PermissionsExt;
    let mode = |path: &Path| std::fs::metadata(path).unwrap().permissions().mode() & 0o7777;
    let directory = tempfile::tempdir().unwrap();
    let witness = directory.path().join("testigo");
    std::fs::write(&witness, b"").unwrap();
    assert_ne!(
        mode(&witness) & 0o077,
        0,
        "la máscara del proceso ya crea archivos privados: ejecuta las pruebas con umask 022"
    );
    let renamed = directory.path().join("renombrada.slines");
    assert_eq!(DiskFiles.write_new(&renamed, BYTES), Ok(()));
    assert_eq!(mode(&renamed), 0o600);
    let in_place = directory.path().join("en-su-sitio.slines");
    assert_eq!(publish_without_exclusive_rename(&in_place), Ok(()));
    assert_eq!(mode(&in_place), 0o600);
}
