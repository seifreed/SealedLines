//! Lo que no se abre como almacén: cada rechazo con su resultado, el motivo
//! que consta y el archivo tal como estaba.
use super::*;

/// Almacén de la fuente creado y cerrado, con sus bytes. Lo usan las pruebas
/// de enlaces y de modos de archivo, que son de Unix.
#[cfg(unix)]
fn closed_store() -> (tempfile::TempDir, std::path::PathBuf, Vec<u8>) {
    let (temp, path, vault) = source_vault();
    vault.lock();
    let bytes = std::fs::read(&path).unwrap();
    (temp, path, bytes)
}

/// Intenta abrir `path` y devuelve lo que dijo y lo que constó.
fn unlock_refused(path: &Path) -> (Result<(), VaultError>, Vec<Value>) {
    capture(|| SourceVault::unlock(path, phrase()).map(|_| ()))
}

/// El único evento de un rechazo de apertura con ese motivo.
fn only_rejection<'a>(events: &'a [Value], name: &str, reason: &str) -> &'a Value {
    assert_clean(events);
    assert_eq!(events.len(), 1, "{events:?}");
    let rejected = named(events, name);
    assert_eq!(rejected.len(), 1, "{events:?}");
    assert_eq!(rejected[0]["level"], "WARN");
    assert_eq!(rejected[0]["reason"], reason);
    assert_eq!(rejected[0]["error_code"], "VAULT_OPEN");
    rejected[0]
}

/// Almacén de la fuente cerrado tras ejecutar `alter` en su propia conexión,
/// con sus bytes.
fn altered_store(alter: &str) -> (tempfile::TempDir, std::path::PathBuf, Vec<u8>) {
    let (temp, path, vault) = source_vault();
    vault.connection.execute_batch(alter).unwrap();
    vault.lock();
    let bytes = std::fs::read(&path).unwrap();
    (temp, path, bytes)
}

/// El enlace apunta a un almacén válido, que con esa frase se abriría: si se
/// siguiera, el resultado sería un almacén abierto.
#[cfg(unix)]
#[test]
fn v21_symlink_to_a_valid_store_is_refused_and_its_target_left_untouched() {
    let _serial = TEST_LOCK.lock();
    let (temp, actual, before) = closed_store();
    let path = temp.path().join("enlace.db");
    std::os::unix::fs::symlink(&actual, &path).unwrap();
    let (result, events) = unlock_refused(&path);
    assert_eq!(result, Err(VaultError::Open));
    let rejected = only_rejection(&events, "vault.open_rejected", "not_regular");
    assert_eq!(rejected["mode"], "source");
    assert_eq!(std::fs::read(&actual).unwrap(), before);
    // Ni siquiera se pidió el bloqueo de sesión con ese nombre.
    assert!(!path.with_added_extension("lock").exists());
    // El destino sigue siendo un almacén que se abre por su nombre.
    SourceVault::unlock(&actual, phrase()).unwrap().lock();
}

/// Una carpeta con el nombre del almacén tampoco es un archivo regular.
#[test]
fn v21_folder_in_place_of_the_store_is_refused_as_not_regular() {
    let _serial = TEST_LOCK.lock();
    let temp = private_temp();
    let path = temp.path().join("source.db");
    std::fs::create_dir(&path).unwrap();
    let (result, events) = unlock_refused(&path);
    assert_eq!(result, Err(VaultError::Open));
    only_rejection(&events, "vault.open_rejected", "not_regular");
    assert!(path.is_dir());
}

/// Un archivo vacío no es un almacén: el motor lo abriría como una base
/// nueva. Se rechaza antes de entregárselo y sigue vacío.
#[test]
fn v21_empty_file_in_place_of_the_store_is_refused_and_left_empty() {
    let _serial = TEST_LOCK.lock();
    let temp = private_temp();
    let path = temp.path().join("source.db");
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    crate::privacy::owner_only(&mut options);
    drop(options.open(&path).unwrap());
    let (result, events) = unlock_refused(&path);
    assert_eq!(result, Err(VaultError::Open));
    only_rejection(&events, "vault.open_rejected", "empty");
    assert_eq!(std::fs::metadata(&path).unwrap().len(), 0);
    assert!(!path.with_added_extension("lock").exists());
}

/// Un almacén que otros usuarios pueden leer no se abre, aunque la frase
/// sea la suya; devuelto a su usuario, se abre.
#[cfg(unix)]
#[test]
fn v21_store_readable_by_others_is_refused_until_it_is_private_again() {
    use std::os::unix::fs::PermissionsExt;
    let _serial = TEST_LOCK.lock();
    let (_temp, path, before) = closed_store();
    for mode in [0o644, 0o640, 0o604, 0o660] {
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(mode)).unwrap();
        let (result, events) = unlock_refused(&path);
        assert_eq!(result, Err(VaultError::Open), "{mode:o}");
        only_rejection(&events, "vault.open_rejected", "permissions");
    }
    assert_eq!(std::fs::read(&path).unwrap(), before);
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
    SourceVault::unlock(&path, phrase()).unwrap().lock();
}

/// Sin carpeta no hay almacén que abrir ni que crear, y no se crea ninguna.
#[test]
fn v21_store_in_a_folder_that_does_not_exist_is_neither_opened_nor_created() {
    let _serial = TEST_LOCK.lock();
    let temp = private_temp();
    let folder = temp.path().join("ausente");
    let path = folder.join("source.db");
    let (result, events) = unlock_refused(&path);
    assert_eq!(result, Err(VaultError::Open));
    let refused = only_rejection(&events, "vault.parent_insecure", "metadata");
    assert_eq!(refused["error_type"], "NotFound");
    let (created, events) = capture(|| SourceVault::create(&path, phrase()).map(|_| ()));
    assert_eq!(created, Err(VaultError::Open));
    only_rejection(&events, "vault.parent_insecure", "metadata");
    assert!(!folder.exists());
}

/// Donde tendría que estar la carpeta hay un archivo.
#[test]
fn v21_store_below_a_regular_file_is_refused_and_the_file_left_untouched() {
    let _serial = TEST_LOCK.lock();
    let temp = private_temp();
    let file = temp.path().join("archivo");
    std::fs::write(&file, b"contenido sintetico").unwrap();
    let (result, events) = unlock_refused(&file.join("source.db"));
    assert_eq!(result, Err(VaultError::Open));
    let refused = only_rejection(&events, "vault.parent_insecure", "not_directory");
    assert!(refused.get("error_type").is_none(), "{refused}");
    assert_eq!(std::fs::read(&file).unwrap(), b"contenido sintetico");
}

/// Una ruta sin carpeta que la contenga.
#[test]
fn v21_store_path_without_a_parent_is_refused() {
    let _serial = TEST_LOCK.lock();
    let (result, events) = unlock_refused(Path::new(""));
    assert_eq!(result, Err(VaultError::Open));
    let refused = only_rejection(&events, "vault.parent_insecure", "no_parent");
    assert!(refused.get("error_type").is_none(), "{refused}");
}

/// Un almacén escrito por una versión posterior: no se abre ni se toca, y
/// consta el número de esquema que se encontró.
#[test]
fn v21_store_with_a_newer_schema_is_refused_and_left_untouched() {
    let _serial = TEST_LOCK.lock();
    let (_temp, path, before) = altered_store("PRAGMA user_version=4;");
    let (result, events) = unlock_refused(&path);
    assert_eq!(result, Err(VaultError::Open));
    let rejected = only_rejection(&events, "vault.open_rejected", "version");
    assert_eq!(rejected["version"], 4);
    assert_eq!(rejected["mode"], "source");
    assert_eq!(std::fs::read(&path).unwrap(), before);
}

/// El esquema cero es el de una base que nadie llegó a inicializar.
#[test]
fn v21_store_without_a_schema_number_is_refused_and_left_untouched() {
    let _serial = TEST_LOCK.lock();
    let (_temp, path, before) = altered_store("PRAGMA user_version=0;");
    let (result, events) = unlock_refused(&path);
    assert_eq!(result, Err(VaultError::Open));
    let rejected = only_rejection(&events, "vault.open_rejected", "version");
    assert_eq!(rejected["version"], 0);
    assert_eq!(std::fs::read(&path).unwrap(), before);
}

/// Una base SQLCipher con la frase correcta y otra marca no es un almacén
/// de SealedLines.
#[test]
fn v21_store_with_another_marker_is_refused_and_left_untouched() {
    let _serial = TEST_LOCK.lock();
    let (_temp, path, before) = altered_store("UPDATE meta SET marker='otra-aplicacion';");
    let (result, events) = unlock_refused(&path);
    assert_eq!(result, Err(VaultError::Open));
    let rejected = only_rejection(&events, "vault.open_rejected", "marker");
    assert!(rejected.get("error_type").is_none(), "{rejected}");
    assert_eq!(std::fs::read(&path).unwrap(), before);
}

/// Sin la tabla de identidad tampoco: consta el código del motor, no su texto.
#[test]
fn v21_store_without_its_identity_is_refused_and_left_untouched() {
    let _serial = TEST_LOCK.lock();
    let (_temp, path, before) = altered_store("DROP TABLE meta;");
    let (result, events) = unlock_refused(&path);
    assert_eq!(result, Err(VaultError::Open));
    let rejected = only_rejection(&events, "vault.open_rejected", "marker");
    assert_eq!(rejected["error_type"], "Unknown");
    assert_eq!(std::fs::read(&path).unwrap(), before);
}

/// Con la tabla de identidad vacía tampoco: consta que no había fila.
#[test]
fn v21_store_with_an_empty_identity_is_refused_and_left_untouched() {
    let _serial = TEST_LOCK.lock();
    let (_temp, path, before) = altered_store("DELETE FROM meta;");
    let (result, events) = unlock_refused(&path);
    assert_eq!(result, Err(VaultError::Open));
    let rejected = only_rejection(&events, "vault.open_rejected", "marker");
    assert_eq!(rejected["error_type"], "NoRows");
    assert_eq!(std::fs::read(&path).unwrap(), before);
}

/// La comprobación silenciosa de una frase tampoco sigue un enlace, aunque
/// lleve a un almacén que esa frase abre.
#[cfg(unix)]
#[test]
fn phrase_check_does_not_follow_a_link_to_a_store_it_would_open() {
    let _serial = TEST_LOCK.lock();
    let (temp, path, _bytes) = closed_store();
    let link = temp.path().join("enlace.db");
    std::os::unix::fs::symlink(&path, &link).unwrap();
    let frase = phrase();
    assert!(phrase_opens(&path, frase.as_str()));
    assert!(!phrase_opens(&link, frase.as_str()));
}

/// Un archivo que el motor no puede abrir no lo abre ninguna frase, y
/// tampoco se abre como almacén: consta el fallo del motor, con su paso.
#[cfg(unix)]
#[test]
fn store_file_the_engine_cannot_open_is_opened_by_no_phrase_and_noted() {
    use std::os::unix::fs::PermissionsExt;
    let _serial = TEST_LOCK.lock();
    let (_temp, path, _bytes) = closed_store();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o000)).unwrap();
    // La premisa: quien ejecuta la prueba no puede leerlo (no es superusuario).
    assert!(std::fs::read(&path).is_err());
    let opens = phrase_opens(&path, phrase().as_str());
    let (result, events) = unlock_refused(&path);
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
    assert!(!opens);
    assert_eq!(result, Err(VaultError::Open));
    assert_eq!(events.len(), 1, "{events:?}");
    assert_eq!(events[0]["event_name"], "vault.engine");
    assert_eq!(events[0]["step"], "open");
    assert_eq!(events[0]["level"], "ERROR");
    assert_eq!(events[0]["error_code"], "VAULT_OPEN");
}

/// Que el almacén ya existe se dice aunque otra sesión lo tenga abierto: no
/// se contesta «ocupado» a quien intenta crear encima.
#[test]
fn create_over_a_store_open_in_another_session_says_it_exists() {
    let _serial = TEST_LOCK.lock();
    let (_temp, path, open) = source_vault();
    let (result, events) = capture(|| SourceVault::create(&path, phrase()).map(|_| ()));
    assert_eq!(result, Err(VaultError::Exists));
    assert_eq!(events.len(), 1, "{events:?}");
    assert_eq!(events[0]["event_name"], "vault.create_rejected");
    open.lock();
}
