//! La puerta de los almacenes: qué dice de un almacén que no puede mirar.
use super::*;
use sealedlines_app::ports::StoreGate as _;

/// Auditoría 7: que haya un almacén es lo que decide si se ofrece abrirlo o
/// crearlo. Una carpeta por la que no se puede preguntar no es una carpeta
/// sin almacén: se da por creado, y abrirlo dirá que no se pudo. La ruta es
/// un enlace que se apunta a sí mismo, así que la prueba no depende de
/// permisos y vale también como administrador.
#[cfg(unix)]
#[test]
fn store_that_cannot_be_checked_is_not_reported_as_missing() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("bucle");
    std::os::unix::fs::symlink(&root, &root).unwrap();
    let gate = VaultGate::new(root);
    for mode in Mode::ALL {
        assert!(gate.exists(mode), "{mode:?}");
    }
}

#[test]
fn store_is_missing_in_an_empty_or_absent_folder() {
    let temp = tempfile::tempdir().unwrap();
    for root in [temp.path().to_path_buf(), temp.path().join("ausente")] {
        let gate = VaultGate::new(root);
        for mode in Mode::ALL {
            assert!(!gate.exists(mode), "{mode:?}");
        }
    }
}
