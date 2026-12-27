//! Qué se comprueba primero cuando un almacén falla por dos motivos a la
//! vez, y que la frase vale entera.
use super::*;
use crate::vault::create::unfinished_mark;

/// Intenta abrir `path` como fuente y devuelve el motivo del único rechazo.
fn refusal_of(path: &Path, event: &str) -> String {
    let (result, events) = capture(|| SourceVault::unlock(path, phrase()).map(|_| ()));
    assert!(result.is_err());
    let rejected = named(&events, event);
    assert_eq!(rejected.len(), 1, "{events:?}");
    rejected[0]["reason"].as_str().unwrap().to_owned()
}

/// Almacén de la fuente cerrado tras ejecutar `alter` en su propia conexión.
fn altered(alter: &str) -> (tempfile::TempDir, std::path::PathBuf, Vec<u8>) {
    let (temp, path, vault) = source_vault();
    vault.connection.execute_batch(alter).unwrap();
    vault.lock();
    let bytes = std::fs::read(&path).unwrap();
    (temp, path, bytes)
}

/// La clave es la frase entera, byte a byte: otra frase que solo comparte
/// con ella tantos bytes como letras tiene no abre el almacén.
#[test]
fn phrase_with_letters_of_several_bytes_counts_whole() {
    let _serial = TEST_LOCK.lock();
    let temp = private_temp();
    let path = temp.path().join("source.db");
    let written = format!("{}{}", "é".repeat(12), "a".repeat(12));
    let alike = format!("{}{}", "é".repeat(12), "b".repeat(12));
    SourceVault::create(&path, phrase_of(&written))
        .unwrap()
        .lock();
    let other = SourceVault::unlock(&path, phrase_of(&alike)).map(|_| ());
    assert_eq!(other, Err(VaultError::Open));
    SourceVault::unlock(&path, phrase_of(&written))
        .unwrap()
        .lock();
}

/// Una base de otra aplicación con un esquema anterior no se migra antes de
/// rechazarla: el archivo queda como estaba.
#[test]
fn foreign_store_at_an_older_schema_is_refused_before_migrating() {
    let _serial = TEST_LOCK.lock();
    let alter =
        "UPDATE meta SET marker='otra-aplicacion'; DROP TABLE outbox; PRAGMA user_version=2;";
    let (_temp, path, before) = altered(alter);
    assert_eq!(refusal_of(&path, "vault.open_rejected"), "marker");
    assert_eq!(std::fs::read(&path).unwrap(), before);
}

/// Un esquema que esta versión no abre se dice antes de mirar de quién es.
#[test]
fn newer_schema_is_said_before_the_marker() {
    let _serial = TEST_LOCK.lock();
    let alter = "UPDATE meta SET marker='otra-aplicacion'; PRAGMA user_version=4;";
    let (_temp, path, _before) = altered(alter);
    assert_eq!(refusal_of(&path, "vault.open_rejected"), "version");
}

/// Lo que no es de SealedLines se dice antes que el modo: de un archivo
/// ajeno no se cuenta para qué lado era.
#[test]
fn another_marker_is_said_before_the_other_mode() {
    let _serial = TEST_LOCK.lock();
    let alter = "UPDATE meta SET marker='otra-aplicacion', mode='viewer';";
    let (_temp, path, _before) = altered(alter);
    assert_eq!(refusal_of(&path, "vault.open_rejected"), "marker");
}

/// Con la marca de una creación a medias al lado: lo que no es un archivo
/// se dice antes, y un archivo vacío consta como creación sin terminar.
#[test]
fn unfinished_mark_is_said_after_not_regular_and_before_empty() {
    let _serial = TEST_LOCK.lock();
    let temp = private_temp();
    let folder = temp.path().join("source.db");
    std::fs::create_dir(&folder).unwrap();
    std::fs::write(unfinished_mark(&folder), b"").unwrap();
    assert_eq!(refusal_of(&folder, "vault.open_rejected"), "not_regular");
    let empty = temp.path().join("otra.db");
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    crate::privacy::owner_only(&mut options);
    drop(options.open(&empty).unwrap());
    std::fs::write(unfinished_mark(&empty), b"").unwrap();
    assert_eq!(refusal_of(&empty, "vault.open_rejected"), "unfinished");
}

/// Crear donde ya hay un almacén, en una carpeta que otros pueden leer:
/// primero se dice la carpeta.
#[cfg(unix)]
#[test]
fn open_folder_is_said_before_the_store_that_exists() {
    use std::os::unix::fs::PermissionsExt;
    let _serial = TEST_LOCK.lock();
    let (temp, path, vault) = source_vault();
    vault.lock();
    std::fs::set_permissions(temp.path(), std::fs::Permissions::from_mode(0o755)).unwrap();
    let (result, events) = capture(|| SourceVault::create(&path, phrase()).map(|_| ()));
    std::fs::set_permissions(temp.path(), std::fs::Permissions::from_mode(0o700)).unwrap();
    assert_eq!(result, Err(VaultError::Open));
    assert_eq!(events.len(), 1, "{events:?}");
    assert_eq!(
        named(&events, "vault.parent_insecure")[0]["reason"],
        "permissions"
    );
}

/// Un expediente guardado bajo otro recibo y con otra revisión: se dice el
/// recibo.
#[test]
fn case_under_another_receipt_and_revision_says_the_receipt() {
    let _serial = TEST_LOCK.lock();
    let temp = private_temp();
    let (vault, _viewer) = viewer_vault(&temp.path().join("viewer.db"));
    let alter = "UPDATE cases SET receipt_id='recibo-sintetico-ajeno', revision=revision+1;";
    vault.connection.execute_batch(alter).unwrap();
    let (result, events) = capture(|| vault.load_viewer("recibo-sintetico-ajeno").map(|_| ()));
    assert_eq!(result, Err(VaultError::Open));
    assert_eq!(named(&events, "vault.integrity_failure")[0]["step"], "id");
}
