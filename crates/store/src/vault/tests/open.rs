//! Abrir y crear con SQLCipher real: frase, modos, archivos y migración.
use super::*;

#[test]
fn v21_real_cipher_reopen_wrong_phrase_and_no_overwrite() {
    let _serial = TEST_LOCK.lock();
    let temp = private_temp();
    let path = temp.path().join("source.db");
    let mut vault = Vault::create(&path, Mode::Source, phrase()).unwrap();
    assert!(vault.cipher_version().starts_with('4'));
    vault.connection.execute_batch("CREATE TABLE synthetic (text TEXT NOT NULL); INSERT INTO synthetic VALUES ('MARCADOR_PRIVADO_SQLCIPHER');").unwrap();
    assert!(matches!(
        Vault::unlock(&path, Mode::Source, phrase()),
        Err(VaultError::Locked)
    ));
    vault.lock();
    let before = std::fs::read(&path).unwrap();
    assert!(
        !before
            .windows(b"MARCADOR_PRIVADO_SQLCIPHER".len())
            .any(|w| w == b"MARCADOR_PRIVADO_SQLCIPHER")
    );
    assert!(!before.starts_with(b"SQLite format 3"));
    assert!(matches!(
        Vault::unlock(
            &path,
            Mode::Source,
            phrase_of("otra frase sintética incorrecta")
        ),
        Err(VaultError::Open)
    ));
    assert!(matches!(
        Vault::create(&path, Mode::Source, phrase()),
        Err(VaultError::Exists)
    ));
    assert_eq!(std::fs::read(&path).unwrap(), before);
    vault = Vault::unlock(&path, Mode::Source, phrase()).unwrap();
    let marker: String = vault
        .connection
        .query_row("SELECT text FROM synthetic", [], |r| r.get(0))
        .unwrap();
    assert_eq!(marker, "MARCADOR_PRIVADO_SQLCIPHER");
    assert_eq!(
        vault
            .connection
            .pragma_query_value(None, "temp_store", |r| r.get::<_, u32>(0))
            .unwrap(),
        2
    );
    let sqlite = if cfg!(target_os = "macos") {
        "/usr/bin/sqlite3"
    } else {
        "sqlite3"
    };
    if let Ok(result) = std::process::Command::new(sqlite)
        .arg(&path)
        .arg("SELECT * FROM synthetic;")
        .output()
    {
        assert!(!result.status.success());
    } else {
        eprintln!("SQLite ordinario no disponible: comprobación externa pendiente");
    }
}

#[test]
fn v27_independent_modes_and_transaction_rollback() {
    let _serial = TEST_LOCK.lock();
    let temp = private_temp();
    let source = temp.path().join("source.db");
    let viewer = temp.path().join("viewer.db");
    let vault = Vault::create(&source, Mode::Source, phrase()).unwrap();
    vault.lock();
    assert!(matches!(
        Vault::unlock(&source, Mode::Viewer, phrase()),
        Err(VaultError::Mode)
    ));
    let mut vault = Vault::create(&viewer, Mode::Viewer, phrase()).unwrap();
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
    assert_eq!(vault.mode(), Mode::Viewer);
}

#[test]
fn v21_phrase_policy_missing_file_and_symlinks() {
    let _serial = TEST_LOCK.lock();
    let temp = private_temp();
    let path = temp.path().join("absent.db");
    assert!(matches!(
        Vault::unlock(&path, Mode::Source, phrase()),
        Err(VaultError::Open)
    ));
    assert!(!path.exists());
    #[cfg(unix)]
    {
        let actual = temp.path().join("actual.db");
        std::fs::write(&actual, b"no modificar").unwrap();
        std::os::unix::fs::symlink(&actual, &path).unwrap();
        assert!(matches!(
            Vault::unlock(&path, Mode::Source, phrase()),
            Err(VaultError::Open)
        ));
        assert_eq!(std::fs::read(actual).unwrap(), b"no modificar");
    }
}

#[test]
fn v21_migration_keeps_cases_rolls_back_on_failure_and_rejects_invalid_state() {
    let _serial = TEST_LOCK.lock();
    let temp = private_temp();
    let path = temp.path().join("viewer.db");
    let (mut vault, viewer) = viewer_vault(&path);
    let id = viewer.receipt_id();
    vault
        .connection
        .execute_batch("DROP TABLE outbox; PRAGMA user_version=2;")
        .unwrap();
    vault.migrate(vault.stored_schema().unwrap()).unwrap();
    assert_eq!(stored_comparison(&vault, id), Comparison::Pending);
    vault
        .connection
        .execute("UPDATE cases SET state=x'00' WHERE receipt_id=?1", [id])
        .unwrap();
    assert!(matches!(vault.load_viewer(id), Err(VaultError::Open)));
    vault
        .connection
        .execute_batch("PRAGMA user_version=1;")
        .unwrap();
    assert!(matches!(
        vault.migrate(vault.stored_schema().unwrap()),
        Err(VaultError::Write)
    ));
    assert_eq!(user_version(&vault), 1);
    vault
        .connection
        .execute_batch("DROP TABLE outbox; DROP TABLE cases; PRAGMA user_version=1;")
        .unwrap();
    vault.lock();
    let vault = Vault::unlock(&path, Mode::Viewer, phrase()).unwrap();
    assert!(vault.list_cases(0).unwrap().is_empty());
    assert_eq!(user_version(&vault), 3);
}
