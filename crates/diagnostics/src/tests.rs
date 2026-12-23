use std::os::unix::fs::PermissionsExt;

use super::file_sink;

fn mode(path: &std::path::Path) -> u32 {
    // Un directorio ausente da 0 y hace fallar la comparación de permisos.
    std::fs::metadata(path).map_or(0, |metadata| metadata.permissions().mode() & 0o777)
}

#[test]
fn el_directorio_nuevo_se_crea_privado() {
    let root = tempfile::tempdir().unwrap();
    let created = root.path().join("nuevo");
    let _sink = file_sink(&created, 2).unwrap();
    assert_eq!(mode(&created), 0o700);
}

#[test]
fn el_directorio_existente_conserva_sus_permisos() {
    let root = tempfile::tempdir().unwrap();
    let existing = root.path().join("existente");
    std::fs::create_dir(&existing).unwrap();
    std::fs::set_permissions(&existing, std::fs::Permissions::from_mode(0o755)).unwrap();
    let _sink = file_sink(&existing, 2).unwrap();
    assert_eq!(mode(&existing), 0o755, "no se cambian permisos ajenos");
}

#[test]
fn un_directorio_relativo_se_rechaza() {
    assert!(file_sink(std::path::Path::new("relativo"), 2).is_err());
}
