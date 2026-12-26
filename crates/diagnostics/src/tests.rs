use std::os::unix::fs::PermissionsExt;

use super::{file_sink, panic_site};

fn mode(path: &std::path::Path) -> u32 {
    // Un directorio ausente da 0 y hace fallar la comparación de permisos.
    std::fs::metadata(path).map_or(0, |metadata| metadata.permissions().mode() & 0o777)
}

#[test]
fn new_directory_is_created_private() {
    let root = tempfile::tempdir().unwrap();
    let created = root.path().join("nuevo");
    let _sink = file_sink(&created, 2).unwrap();
    assert_eq!(mode(&created), 0o700);
}

#[test]
fn existing_directory_keeps_its_permissions() {
    let root = tempfile::tempdir().unwrap();
    let existing = root.path().join("existente");
    std::fs::create_dir(&existing).unwrap();
    std::fs::set_permissions(&existing, std::fs::Permissions::from_mode(0o755)).unwrap();
    let _sink = file_sink(&existing, 2).unwrap();
    assert_eq!(mode(&existing), 0o755, "no se cambian permisos ajenos");
}

#[test]
fn relative_directory_is_rejected() {
    let refused = file_sink(std::path::Path::new("relativo"), 2).map(|_| ());
    // Se rechaza por la ruta, antes de tocar el disco: no es un fallo de este.
    assert_eq!(
        refused.map_err(|error| error.kind()),
        Err(std::io::ErrorKind::InvalidInput)
    );
}

/// De la ruta del código solo queda el archivo, la escriba el sistema que
/// la escriba: con barras, con barras invertidas o sin directorio.
#[test]
fn panic_site_keeps_the_file_and_the_line_whatever_the_separator() {
    for path in [
        "/home/alguien/proyecto/src/main.rs",
        "C:\\Users\\alguien\\proyecto\\src\\main.rs",
        "C:\\Users\\alguien\\proyecto/src/main.rs",
        "main.rs",
    ] {
        assert_eq!(panic_site(path, 7), "main.rs:7", "{path}");
    }
}
