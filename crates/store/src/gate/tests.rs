//! La puerta de los almacenes: qué dice de un almacén que no puede mirar.
use super::*;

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

/// Frase sintética que cumple la política.
#[cfg(unix)]
fn phrase() -> Phrase {
    Phrase::new(zeroize::Zeroizing::new(
        "frase sintética exclusiva de las pruebas".into(),
    ))
    .unwrap()
}

/// La carpeta de datos queda reservada a su usuario, la cree la puerta o
/// existiera ya abierta a los demás.
#[cfg(unix)]
#[test]
fn prepared_folder_is_private_whether_it_was_missing_or_open_to_others() {
    use crate::tests::shared::mode_of;
    use std::os::unix::fs::PermissionsExt;
    let temp = tempfile::tempdir().unwrap();
    let missing = temp.path().join("nueva");
    let open = temp.path().join("abierta");
    std::fs::create_dir(&open).unwrap();
    std::fs::set_permissions(&open, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(mode_of(&open), 0o755);
    for root in [missing, open] {
        assert!(VaultGate::new(root.clone()).prepare().is_ok());
        assert_eq!(mode_of(&root), 0o700, "{:?}", root.file_name());
    }
}

/// El almacén, su bloqueo de sesión y su registro de guarda nacen
/// reservados a su usuario, y la marca de creación no queda.
#[cfg(unix)]
#[test]
fn created_store_lock_and_guard_are_private_files() {
    use crate::tests::shared::{mode_of, require_permissive_umask};
    let _serial = crate::test_support::TEST_LOCK.lock();
    let temp = tempfile::tempdir().unwrap();
    require_permissive_umask(temp.path());
    let root = temp.path().join("datos");
    let gate = VaultGate::new(root.clone());
    gate.prepare().unwrap();
    for mode in Mode::ALL {
        drop(gate.create(mode, phrase()).unwrap());
        gate.refresh_guard(mode);
    }
    let mut names: Vec<String> = std::fs::read_dir(&root)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    assert_eq!(
        names,
        [
            "source.db",
            "source.db.guard",
            "source.db.lock",
            "viewer.db",
            "viewer.db.guard",
            "viewer.db.lock"
        ]
    );
    for name in names {
        assert_eq!(mode_of(&root.join(&name)), 0o600, "{name}");
    }
}

/// Un bloqueo de sesión que falta (lo retiró una limpieza, o el almacén se
/// copió sin él) se vuelve a crear al abrir, también privado.
#[cfg(unix)]
#[test]
fn lock_recreated_on_unlock_is_a_private_file() {
    use crate::tests::shared::{mode_of, require_permissive_umask};
    let _serial = crate::test_support::TEST_LOCK.lock();
    let temp = tempfile::tempdir().unwrap();
    require_permissive_umask(temp.path());
    let gate = VaultGate::new(temp.path().join("datos"));
    gate.prepare().unwrap();
    drop(gate.create(Mode::Source, phrase()).unwrap());
    let lock = gate.store(Mode::Source).with_added_extension("lock");
    std::fs::remove_file(&lock).unwrap();
    drop(gate.unlock(Mode::Source, phrase()).unwrap());
    assert_eq!(mode_of(&lock), 0o600);
}

/// La puerta entrega el almacén del modo que se le pide, al crearlo y al
/// abrirlo: el del lector no es el de la fuente con otro nombre.
#[cfg(unix)]
#[test]
fn gate_hands_out_the_store_of_the_mode_asked_for() {
    let _serial = crate::test_support::TEST_LOCK.lock();
    let temp = crate::tests::shared::private_temp();
    let gate = VaultGate::new(temp.path().to_path_buf());
    for mode in Mode::ALL {
        let mut created = gate.create(mode, phrase()).unwrap();
        assert_eq!(created.mode(), mode);
        assert_eq!(created.viewer().is_some(), mode == Mode::Viewer);
        assert_eq!(created.source().is_some(), mode == Mode::Source);
        drop(created);
        let mut opened = gate.unlock(mode, phrase()).unwrap();
        assert_eq!(opened.mode(), mode);
        assert_eq!(opened.viewer().is_some(), mode == Mode::Viewer);
        assert_eq!(opened.source().is_some(), mode == Mode::Source);
    }
}

/// Olvidar la carpeta de datos la retira si quedó vacía, y no la toca si
/// contiene algo, que no es de la puerta.
#[test]
fn forgotten_folder_goes_away_only_when_it_is_empty() {
    let temp = tempfile::tempdir().unwrap();
    let empty = temp.path().join("vacia");
    let used = temp.path().join("ocupada");
    for root in [&empty, &used] {
        std::fs::create_dir(root).unwrap();
    }
    std::fs::write(used.join("ajeno.txt"), b"contenido ajeno").unwrap();
    VaultGate::new(empty.clone()).forget_directory();
    VaultGate::new(used.clone()).forget_directory();
    assert!(!empty.exists());
    assert_eq!(
        std::fs::read(used.join("ajeno.txt")).unwrap(),
        b"contenido ajeno"
    );
}

/// Los pasos de `privacy.directory_failed` que constan al preparar `root`.
#[cfg(unix)]
fn steps_of_preparing(root: &std::path::Path) -> Vec<(String, String)> {
    use sealedlines_diagnostics::testing::{capture, named};
    let (result, events) = capture(|| VaultGate::new(root.to_path_buf()).prepare());
    assert!(result.is_err());
    assert_eq!(events.len(), 1, "{events:?}");
    assert!(!format!("{events:?}").contains(&root.display().to_string()));
    named(&events, "privacy.directory_failed")
        .iter()
        .map(|event| {
            let field = |name: &str| event[name].as_str().unwrap().to_owned();
            (field("step"), field("error_type"))
        })
        .collect()
}

/// Una carpeta de datos que no se puede crear consta con ese paso y el tipo
/// del fallo, nunca con la ruta.
#[cfg(unix)]
#[test]
fn folder_that_cannot_be_created_is_noted_with_its_step() {
    let temp = tempfile::tempdir().unwrap();
    let file = temp.path().join("archivo");
    std::fs::write(&file, b"sintetico").unwrap();
    assert_eq!(
        steps_of_preparing(&file.join("datos")),
        [("create".to_owned(), "NotADirectory".to_owned())]
    );
}

/// Una carpeta que existe pero no es de quien ejecuta la aplicación no se
/// puede reservar: consta el paso de los permisos.
#[cfg(unix)]
#[test]
fn folder_whose_permissions_cannot_be_changed_is_noted_with_its_step() {
    use std::os::unix::fs::MetadataExt;
    let temp = tempfile::tempdir().unwrap();
    let foreign = std::path::Path::new("/");
    // La premisa: la raíz del sistema no es de quien ejecuta la prueba. Como
    // superusuario la prueba cambiaría sus permisos: falla antes de tocarla.
    let mine = std::fs::metadata(temp.path()).unwrap().uid();
    assert_ne!(
        std::fs::metadata(foreign).unwrap().uid(),
        mine,
        "ejecuta las pruebas sin privilegios"
    );
    let steps = steps_of_preparing(foreign);
    assert_eq!(steps.len(), 1);
    assert_eq!(steps[0].0, "permissions");
    assert!(matches!(
        steps[0].1.as_str(),
        "PermissionDenied" | "ReadOnlyFilesystem"
    ));
}
