//! Abrir con SQLCipher real: frase, modos, archivos en disco y transacciones.
use super::*;

/// Almacén de la fuente abierto, con una fila que lleva el marcador.
fn marked_store_open() -> (tempfile::TempDir, std::path::PathBuf, SourceVault) {
    let (temp, path, vault) = source_vault();
    vault.connection.execute_batch("CREATE TABLE synthetic (text TEXT NOT NULL); INSERT INTO synthetic VALUES ('MARCADOR_PRIVADO_SQLCIPHER');").unwrap();
    (temp, path, vault)
}
/// El mismo almacén ya cerrado.
fn marked_store() -> (tempfile::TempDir, std::path::PathBuf) {
    let (temp, path, vault) = marked_store_open();
    vault.lock();
    (temp, path)
}

#[test]
fn v21_store_is_created_with_sqlcipher_4() {
    let _serial = TEST_LOCK.lock();
    let (_temp, _path, vault) = source_vault();
    assert!(vault.cipher_version().starts_with('4'));
}

#[test]
fn v21_store_open_in_one_session_is_locked_for_another() {
    let _serial = TEST_LOCK.lock();
    let (_temp, path, _vault) = marked_store_open();
    assert!(matches!(
        SourceVault::unlock(&path, phrase()),
        Err(VaultError::Locked)
    ));
}

/// V21: sin base en claro.
#[test]
fn v21_closed_store_file_shows_neither_its_rows_nor_a_sqlite_header() {
    let _serial = TEST_LOCK.lock();
    let (_temp, path) = marked_store();
    let before = std::fs::read(&path).unwrap();
    assert!(
        !before
            .windows(b"MARCADOR_PRIVADO_SQLCIPHER".len())
            .any(|w| w == b"MARCADOR_PRIVADO_SQLCIPHER")
    );
    assert!(!before.starts_with(b"SQLite format 3"));
}

#[test]
fn v21_wrong_phrase_is_refused_and_leaves_the_file_untouched() {
    let _serial = TEST_LOCK.lock();
    let (_temp, path) = marked_store();
    let before = std::fs::read(&path).unwrap();
    assert!(matches!(
        SourceVault::unlock(&path, phrase_of("otra frase sintética incorrecta")),
        Err(VaultError::Open)
    ));
    assert_eq!(std::fs::read(&path).unwrap(), before);
}

/// V21: sin sobrescritura silenciosa.
#[test]
fn v21_create_over_the_store_is_refused_and_leaves_the_file_untouched() {
    let _serial = TEST_LOCK.lock();
    let (_temp, path) = marked_store();
    let before = std::fs::read(&path).unwrap();
    assert!(matches!(
        SourceVault::create(&path, phrase()),
        Err(VaultError::Exists)
    ));
    assert_eq!(std::fs::read(&path).unwrap(), before);
}

/// V21: reapertura correcta de la copia válida.
#[test]
fn v21_right_phrase_reopens_the_store_with_its_rows() {
    let _serial = TEST_LOCK.lock();
    let (_temp, path) = marked_store();
    let vault = SourceVault::unlock(&path, phrase()).unwrap();
    let marker: String = vault
        .connection
        .query_row("SELECT text FROM synthetic", [], |r| r.get(0))
        .unwrap();
    assert_eq!(marker, "MARCADOR_PRIVADO_SQLCIPHER");
}

#[test]
fn v21_reopened_store_keeps_its_temporary_data_in_memory() {
    let _serial = TEST_LOCK.lock();
    let (_temp, path) = marked_store();
    let vault = SourceVault::unlock(&path, phrase()).unwrap();
    assert_eq!(
        vault
            .connection
            .pragma_query_value(None, "temp_store", |r| r.get::<_, u32>(0))
            .unwrap(),
        2
    );
}

/// V21: un lector de SQLite sin la clave no lee el almacén. El lector es el
/// propio motor abierto sin clave, que entonces trata el archivo como una
/// base ordinaria: está siempre disponible, así que la comprobación no puede
/// pasar sin afirmar nada. La misma conexión sí lee una base en claro.
#[test]
fn v21_ordinary_sqlite_cannot_read_the_store() {
    let _serial = TEST_LOCK.lock();
    let (temp, path) = marked_store();
    let read = |file: &std::path::Path| -> rusqlite::Result<String> {
        rusqlite::Connection::open(file)?.query_row("SELECT text FROM synthetic", [], |r| r.get(0))
    };
    let refused = read(&path).unwrap_err();
    assert_eq!(
        refused.sqlite_error_code(),
        Some(rusqlite::ErrorCode::NotADatabase)
    );
    let plain = temp.path().join("en-claro.db");
    rusqlite::Connection::open(&plain)
        .unwrap()
        .execute_batch("CREATE TABLE synthetic (text TEXT NOT NULL); INSERT INTO synthetic VALUES ('MARCADOR_SINTETICO_EN_CLARO');")
        .unwrap();
    assert_eq!(read(&plain).unwrap(), "MARCADOR_SINTETICO_EN_CLARO");
}

#[test]
fn v27_store_of_one_mode_does_not_open_as_the_other() {
    let _serial = TEST_LOCK.lock();
    let temp = private_temp();
    let source = temp.path().join("source.db");
    let vault = SourceVault::create(&source, phrase()).unwrap();
    vault.lock();
    assert!(matches!(
        ViewerVault::unlock(&source, phrase()),
        Err(VaultError::Mode)
    ));
}

#[test]
fn v27_viewer_store_reports_its_mode() {
    let _serial = TEST_LOCK.lock();
    let temp = private_temp();
    let viewer = temp.path().join("viewer.db");
    let vault = ViewerVault::create(&viewer, phrase()).unwrap();
    assert_eq!(vault.mode(), Mode::Viewer);
}

#[test]
fn v20_transaction_dropped_after_a_failed_write_leaves_nothing_of_what_it_wrote() {
    let _serial = TEST_LOCK.lock();
    let temp = private_temp();
    let viewer = temp.path().join("viewer.db");
    let mut vault = ViewerVault::create(&viewer, phrase()).unwrap();
    let tx = vault.connection.transaction().unwrap();
    tx.execute_batch(
        "CREATE TABLE rollback_test (id INTEGER PRIMARY KEY); INSERT INTO rollback_test VALUES(1);",
    )
    .unwrap();
    assert!(
        tx.execute("INSERT INTO rollback_test VALUES(1)", [])
            .is_err()
    );
    drop(tx);
    assert!(
        vault
            .connection
            .prepare("SELECT * FROM rollback_test")
            .is_err()
    );
}

#[test]
fn v21_missing_store_is_neither_opened_nor_created() {
    let _serial = TEST_LOCK.lock();
    let temp = private_temp();
    let path = temp.path().join("absent.db");
    assert!(matches!(
        SourceVault::unlock(&path, phrase()),
        Err(VaultError::Open)
    ));
    assert!(!path.exists());
}

#[cfg(unix)]
#[test]
fn v21_symlink_in_place_of_the_store_is_refused_and_its_target_left_untouched() {
    let _serial = TEST_LOCK.lock();
    let temp = private_temp();
    let path = temp.path().join("absent.db");
    let actual = temp.path().join("actual.db");
    std::fs::write(&actual, b"no modificar").unwrap();
    std::os::unix::fs::symlink(&actual, &path).unwrap();
    assert!(matches!(
        SourceVault::unlock(&path, phrase()),
        Err(VaultError::Open)
    ));
    assert_eq!(std::fs::read(actual).unwrap(), b"no modificar");
}
