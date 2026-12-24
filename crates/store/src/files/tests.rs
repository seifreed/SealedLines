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

/// Solo se escribe en su sitio cuando el volumen dice que no admite el
/// renombrado: cualquier otro fallo se devuelve tal cual, sin archivo.
#[cfg(not(windows))]
#[test]
fn exchange_file_is_not_written_in_place_after_any_other_rename_failure() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("entrega.slines");
    let denied = |_: tempfile::NamedTempFile, _: &Path| Err(ErrorKind::PermissionDenied.into());
    assert_eq!(
        publish(written_temporary(directory.path()), &path, BYTES, denied),
        Err(WriteFailure {
            step: WriteStep::Publish,
            kind: ErrorKind::PermissionDenied,
        })
    );
    assert!(names(directory.path()).is_empty());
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
