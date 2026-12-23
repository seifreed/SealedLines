use super::*;
use crate::{SourceCase, ViewerCase, test_support::TEST_LOCK};
use std::path::Path;
use zeroize::Zeroizing;
fn private_temp() -> tempfile::TempDir {
    let directory = tempfile::tempdir().unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(directory.path(), std::fs::Permissions::from_mode(0o700)).unwrap();
    }
    directory
}
fn phrase() -> Zeroizing<String> {
    Zeroizing::new("frase sintética exclusiva de las pruebas".into())
}
#[test]
fn v21_real_cipher_reopen_wrong_phrase_and_no_overwrite() {
    let _serial = TEST_LOCK.lock();
    let temp = private_temp();
    let path = temp.path().join("source.db");
    let mut vault = Vault::create(&path, Mode::Source, phrase(), phrase()).unwrap();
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
            Zeroizing::new("otra frase sintética incorrecta".into())
        ),
        Err(VaultError::Open)
    ));
    assert!(matches!(
        Vault::create(&path, Mode::Source, phrase(), phrase()),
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
    let vault = Vault::create(&source, Mode::Source, phrase(), phrase()).unwrap();
    vault.lock();
    assert!(matches!(
        Vault::unlock(&source, Mode::Viewer, phrase()),
        Err(VaultError::Mode)
    ));
    let mut vault = Vault::create(&viewer, Mode::Viewer, phrase(), phrase()).unwrap();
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
    assert!(matches!(
        Vault::create(
            &path,
            Mode::Source,
            Zeroizing::new("corta".into()),
            phrase()
        ),
        Err(VaultError::Phrase)
    ));
    assert!(!path.exists());
    assert!(matches!(
        Vault::create(
            &path,
            Mode::Source,
            phrase(),
            Zeroizing::new("confirmación diferente".into())
        ),
        Err(VaultError::Phrase)
    ));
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
fn v03_v05_v19_v26_v27_two_vaults_reopen_and_continue_same_receipt() {
    let _serial = TEST_LOCK.lock();
    use crate::{Comparison, FrozenLine, ImportResult, VisibleLine, verify_initial};
    let temp = private_temp();
    let source_path = temp.path().join("source.db");
    let viewer_path = temp.path().join("viewer.db");
    let mut source_vault = Vault::create(&source_path, Mode::Source, phrase(), phrase()).unwrap();
    let mut viewer_vault = Vault::create(&viewer_path, Mode::Viewer, phrase(), phrase()).unwrap();
    let mut source = SourceCase::new(
        vec![
            FrozenLine {
                alias: "A".into(),
                text: "PRIVADO_PERSISTENCIA".into(),
            },
            FrozenLine {
                alias: "A".into(),
                text: "Contexto ficticio".into(),
            },
            FrozenLine {
                alias: "B".into(),
                text: "Mensaje ficticio".into(),
            },
        ],
        "DESTINO_PRIVADO".into(),
    )
    .unwrap();
    let initial = source
        .decide(source.preview_initial(&[3]).unwrap(), true, false)
        .unwrap()
        .unwrap();
    source_vault.save_source(&source).unwrap();
    let mut viewer = ViewerCase::open(verify_initial(&initial).unwrap()).unwrap();
    viewer_vault.save_viewer(&viewer).unwrap();
    let id = viewer.receipt_id().to_owned();
    viewer.compare_receipt(&id).unwrap();
    viewer_vault.save_viewer(&viewer).unwrap();
    let request = viewer.make_request(2).unwrap();
    viewer_vault.save_viewer(&viewer).unwrap();
    assert!(matches!(
        source_vault.save_viewer(&viewer),
        Err(VaultError::Mode)
    ));
    assert!(matches!(
        viewer_vault.save_source(&source),
        Err(VaultError::Mode)
    ));
    drop(viewer);
    drop(source);
    source_vault.lock();
    viewer_vault.lock();
    let mut source_vault = Vault::unlock(&source_path, Mode::Source, phrase()).unwrap();
    let mut viewer_vault = Vault::unlock(&viewer_path, Mode::Viewer, phrase()).unwrap();
    let mut source = source_vault.load_source(&id).unwrap();
    let mut viewer = viewer_vault.load_viewer(&id).unwrap();
    assert_eq!(viewer.comparison(), Comparison::Matched);
    assert_eq!(source.retry_export(None).unwrap(), initial);
    assert_eq!(viewer.make_request(2).unwrap(), request);
    let grant = source
        .decide(source.preview_request(&request).unwrap(), true, false)
        .unwrap()
        .unwrap();
    source_vault.save_source(&source).unwrap();
    assert_eq!(viewer.incorporate(&grant), Ok(ImportResult::Applied));
    viewer_vault.save_viewer(&viewer).unwrap();
    drop(viewer);
    drop(source);
    source_vault.lock();
    viewer_vault.lock();
    let mut source_vault = Vault::unlock(&source_path, Mode::Source, phrase()).unwrap();
    let viewer_vault = Vault::unlock(&viewer_path, Mode::Viewer, phrase()).unwrap();
    let mut viewer = viewer_vault.load_viewer(&id).unwrap();
    assert_eq!(viewer.incorporate(&grant), Ok(ImportResult::AlreadyApplied));
    assert!(matches!(
        viewer.visible_lines()[0],
        VisibleLine::Private { position: 1 }
    ));
    assert!(
        matches!(&viewer.visible_lines()[1],VisibleLine::Revealed {position:2,text,..} if text=="Contexto ficticio")
    );
    assert_eq!(viewer.receipt_id(), id);
    source_vault.delete_case(&id, true).unwrap();
    assert!(source_vault.load_source(&id).is_err());
    assert_eq!(viewer_vault.load_viewer(&id).unwrap().receipt_id(), id);
    for path in [&source_path, &viewer_path] {
        let bytes = std::fs::read(path).unwrap();
        for marker in [
            "PRIVADO_PERSISTENCIA",
            "DESTINO_PRIVADO",
            "Contexto ficticio",
        ] {
            assert!(!bytes.windows(marker.len()).any(|w| w == marker.as_bytes()));
        }
    }
}

#[test]
fn v19_v21_stale_writes_migration_rollback_and_invalid_state() {
    let _serial = TEST_LOCK.lock();
    use crate::{FrozenLine, verify_initial};
    let temp = private_temp();
    let path = temp.path().join("viewer.db");
    let mut vault = Vault::create(&path, Mode::Viewer, phrase(), phrase()).unwrap();
    let mut source = SourceCase::new(
        vec![
            FrozenLine {
                alias: "A".into(),
                text: "Uno ficticio".into(),
            },
            FrozenLine {
                alias: "B".into(),
                text: "Dos ficticio".into(),
            },
        ],
        "Prueba".into(),
    )
    .unwrap();
    let initial = source
        .decide(source.preview_initial(&[2]).unwrap(), true, false)
        .unwrap()
        .unwrap();
    let viewer = ViewerCase::open(verify_initial(&initial).unwrap()).unwrap();
    vault.save_viewer(&viewer).unwrap();
    let id = viewer.receipt_id();
    let mut first = vault.load_viewer(id).unwrap();
    let mut stale = vault.load_viewer(id).unwrap();
    first.make_request(1).unwrap();
    vault.save_viewer(&first).unwrap();
    stale.compare_receipt(id).unwrap();
    assert!(matches!(vault.save_viewer(&stale), Err(VaultError::Write)));
    assert_eq!(
        vault.load_viewer(id).unwrap().comparison(),
        crate::Comparison::Pending
    );
    vault.connection.execute_batch("CREATE TRIGGER synthetic_write_failure BEFORE UPDATE ON cases BEGIN SELECT RAISE(FAIL,'synthetic'); END;").unwrap();
    first.compare_receipt(id).unwrap();
    assert!(matches!(vault.save_viewer(&first), Err(VaultError::Write)));
    assert_eq!(
        vault.load_viewer(id).unwrap().comparison(),
        crate::Comparison::Pending
    );
    vault
        .connection
        .execute_batch("DROP TRIGGER synthetic_write_failure;")
        .unwrap();
    vault
        .connection
        .execute_batch("DROP TABLE outbox; PRAGMA user_version=2;")
        .unwrap();
    vault.migrate().unwrap();
    assert_eq!(
        vault.load_viewer(id).unwrap().comparison(),
        crate::Comparison::Pending
    );
    vault
        .connection
        .execute("UPDATE cases SET state=x'00' WHERE receipt_id=?1", [id])
        .unwrap();
    assert!(matches!(vault.load_viewer(id), Err(VaultError::Open)));
    vault
        .connection
        .execute_batch("PRAGMA user_version=1;")
        .unwrap();
    assert!(matches!(vault.migrate(), Err(VaultError::Write)));
    assert_eq!(
        vault
            .connection
            .pragma_query_value(None, "user_version", |r| r.get::<_, u32>(0))
            .unwrap(),
        1
    );
    vault
        .connection
        .execute_batch("DROP TABLE outbox; DROP TABLE cases; PRAGMA user_version=1;")
        .unwrap();
    vault.lock();
    let vault = Vault::unlock(&path, Mode::Viewer, phrase()).unwrap();
    assert!(vault.list_cases(0).unwrap().is_empty());
    assert_eq!(
        vault
            .connection
            .pragma_query_value(None, "user_version", |r| r.get::<_, u32>(0))
            .unwrap(),
        3
    );
}

#[test]
fn v19_v21_process_cut_encrypted_journal_and_full_database() {
    use std::{
        process::Command,
        time::{Duration, Instant},
    };
    const MARKER: &str = "MARCADOR_FICTICIO_DE_CORTE_7842";
    if let Ok(directory) = std::env::var("SEALEDLINES_CRASH_TEST") {
        let directory = Path::new(&directory);
        let mut vault = Vault::unlock(&directory.join("cut.db"), Mode::Source, phrase()).unwrap();
        vault
            .connection
            .execute_batch("PRAGMA cache_size=2")
            .unwrap();
        let tx = vault.connection.transaction().unwrap();
        tx.execute("INSERT INTO crash_probe VALUES(?1)", [MARKER.repeat(40000)])
            .unwrap();
        if std::env::var("SEALEDLINES_CRASH_PHASE").unwrap() == "after" {
            tx.commit().unwrap();
        } else {
            // Mantener la transacción viva hasta que el padre termine este proceso.
            std::mem::forget(tx);
        }
        std::fs::write(directory.join("ready"), b"ready").unwrap();
        loop {
            std::thread::park();
        }
    }
    let _serial = TEST_LOCK.lock();
    let temp = private_temp();
    let path = temp.path().join("cut.db");
    let vault = Vault::create(&path, Mode::Source, phrase(), phrase()).unwrap();
    vault
        .connection
        .execute_batch("CREATE TABLE crash_probe(value BLOB NOT NULL)")
        .unwrap();
    vault.lock();
    for (phase, expected) in [("before", 0i64), ("after", 1)] {
        let mut child = Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "vault::tests::v19_v21_process_cut_encrypted_journal_and_full_database",
                "--nocapture",
            ])
            .env("SEALEDLINES_CRASH_TEST", temp.path())
            .env("SEALEDLINES_CRASH_PHASE", phase)
            .spawn()
            .unwrap();
        let deadline = Instant::now() + Duration::from_secs(30);
        while !temp.path().join("ready").exists() {
            if child.try_wait().unwrap().is_some() || Instant::now() > deadline {
                let _ = child.kill();
                let _ = child.wait();
                panic!("El proceso de ensayo no llegó al punto de corte");
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        let mut found_journal = false;
        for entry in std::fs::read_dir(temp.path()).unwrap() {
            let entry = entry.unwrap();
            let bytes = match std::fs::read(entry.path()) {
                Ok(bytes) => bytes,
                // En Windows el bloqueo de sesión que conserva el proceso hijo
                // es obligatorio y abarca todo el archivo `.lock`: leerlo da
                // ERROR_LOCK_VIOLATION (33). Solo se omite si está vacío, y un
                // archivo vacío no puede contener el marcador.
                #[cfg(windows)]
                Err(error) if error.raw_os_error() == Some(33) => {
                    assert_eq!(
                        entry.metadata().unwrap().len(),
                        0,
                        "{:?}",
                        entry.file_name()
                    );
                    continue;
                }
                Err(error) => panic!("{error:?}"),
            };
            assert!(
                !bytes
                    .windows(MARKER.len())
                    .any(|part| part == MARKER.as_bytes())
            );
            found_journal |= entry.file_name().to_string_lossy().ends_with("-journal");
        }
        if phase == "before" {
            assert!(found_journal);
        }
        child.kill().unwrap();
        child.wait().unwrap();
        std::fs::remove_file(temp.path().join("ready")).unwrap();
        let vault = Vault::unlock(&path, Mode::Source, phrase()).unwrap();
        assert_eq!(
            vault
                .connection
                .query_row("SELECT count(*) FROM crash_probe", [], |row| row
                    .get::<_, i64>(0))
                .unwrap(),
            expected
        );
        assert_eq!(
            vault
                .connection
                .query_row("PRAGMA integrity_check", [], |row| row.get::<_, String>(0))
                .unwrap(),
            "ok"
        );
        vault.lock();
    }
    let mut vault = Vault::unlock(&path, Mode::Source, phrase()).unwrap();
    let pages: u32 = vault
        .connection
        .query_row("PRAGMA page_count", [], |row| row.get(0))
        .unwrap();
    vault
        .connection
        .execute_batch(&format!("PRAGMA max_page_count={pages}"))
        .unwrap();
    let tx = vault.connection.transaction().unwrap();
    let error = tx
        .execute("INSERT INTO crash_probe VALUES(zeroblob(4194304))", [])
        .unwrap_err();
    assert!(
        matches!(error, rusqlite::Error::SqliteFailure(code, _) if code.code == rusqlite::ErrorCode::DiskFull)
    );
    drop(tx);
    vault.lock();
    let vault = Vault::unlock(&path, Mode::Source, phrase()).unwrap();
    assert_eq!(
        vault
            .connection
            .query_row("SELECT count(*) FROM crash_probe", [], |row| row
                .get::<_, i64>(0))
            .unwrap(),
        1
    );
}

#[test]
fn v05_process_restart() {
    let _serial = TEST_LOCK.lock();
    use crate::{FrozenLine, ImportResult, VisibleLine, verify_initial};
    if let Some(directory) = std::env::var_os("SEALEDLINES_TEST_RESTART_DIR") {
        let directory = std::path::PathBuf::from(directory);
        let mut source_vault =
            Vault::unlock(&directory.join("source.db"), Mode::Source, phrase()).unwrap();
        let mut viewer_vault =
            Vault::unlock(&directory.join("viewer.db"), Mode::Viewer, phrase()).unwrap();
        let id = viewer_vault.list_cases(0).unwrap().remove(0);
        let mut source = source_vault.load_source(&id).unwrap();
        let mut viewer = viewer_vault.load_viewer(&id).unwrap();
        let request = viewer.make_request(2).unwrap();
        let grant = source
            .decide(source.preview_request(&request).unwrap(), true, false)
            .unwrap()
            .unwrap();
        source_vault.save_source(&source).unwrap();
        assert_eq!(viewer.incorporate(&grant), Ok(ImportResult::Applied));
        viewer_vault.save_viewer(&viewer).unwrap();
        return;
    }
    let temp = private_temp();
    let mut source_vault = Vault::create(
        &temp.path().join("source.db"),
        Mode::Source,
        phrase(),
        phrase(),
    )
    .unwrap();
    let mut viewer_vault = Vault::create(
        &temp.path().join("viewer.db"),
        Mode::Viewer,
        phrase(),
        phrase(),
    )
    .unwrap();
    let session = crate::transcript::ImportSession::parse(include_bytes!(
        "../../../../examples/whatsapp/android.txt"
    ))
    .unwrap();
    let mut session = session;
    let review = session.review_range(2, 4).unwrap();
    let rows: Vec<FrozenLine> = session.accept(review, true, true, true).unwrap();
    let mut source = SourceCase::new(rows, "Destinatario ficticio".into()).unwrap();
    let initial = source
        .decide(source.preview_initial(&[3]).unwrap(), true, false)
        .unwrap()
        .unwrap();
    source_vault.save_source(&source).unwrap();
    let mut viewer = ViewerCase::open(verify_initial(&initial).unwrap()).unwrap();
    let id = viewer.receipt_id().to_owned();
    viewer_vault.save_viewer(&viewer).unwrap();
    viewer.make_request(2).unwrap();
    viewer_vault.save_viewer(&viewer).unwrap();
    drop(viewer);
    drop(source);
    source_vault.lock();
    viewer_vault.lock();
    let result = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "vault::tests::v05_process_restart",
            "--nocapture",
        ])
        .env("SEALEDLINES_TEST_RESTART_DIR", temp.path())
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "El proceso de ensayo debe completar la ampliación"
    );
    let viewer_vault =
        Vault::unlock(&temp.path().join("viewer.db"), Mode::Viewer, phrase()).unwrap();
    let viewer = viewer_vault.load_viewer(&id).unwrap();
    assert_eq!(viewer.receipt_id(), id);
    assert!(matches!(
        viewer.visible_lines()[0],
        VisibleLine::Private { position: 1 }
    ));
    assert!(
        matches!(&viewer.visible_lines()[1],VisibleLine::Revealed {position:2,text,..} if text=="Voy a denunciar el vertido.")
    );
}
// --- Registro de diagnóstico ---

use sealedlines_diagnostics::testing::{capture as capture_all, named};
use serde_json::Value;

/// Solo los eventos de este nivel (almacén, servicio y carpetas): otros
/// módulos del núcleo emiten los suyos y tienen sus propias pruebas.
fn capture<T>(run: impl FnOnce() -> T) -> (T, Vec<Value>) {
    let (result, mut events) = capture_all(run);
    events.retain(|e| matches!(e["component"].as_str(), Some("vault" | "app" | "privacy")));
    (result, events)
}

/// Todo evento lleva nombre y ninguno perdió un campo por no ser admitido.
fn assert_clean(events: &[Value]) {
    assert!(!events.is_empty());
    for event in events {
        assert!(
            event["event_name"].is_string(),
            "evento sin nombre: {event}"
        );
        assert!(!event.to_string().contains("[redacted]"), "{event}");
    }
}
fn at_level(events: &[Value], level: &str) -> usize {
    events.iter().filter(|e| e["level"] == level).count()
}
fn synthetic_viewer() -> ViewerCase {
    use crate::{FrozenLine, verify_initial};
    let mut source = SourceCase::new(
        vec![
            FrozenLine {
                alias: "A".into(),
                text: "Uno ficticio".into(),
            },
            FrozenLine {
                alias: "B".into(),
                text: "Dos ficticio".into(),
            },
        ],
        "Prueba".into(),
    )
    .unwrap();
    let initial = source
        .decide(source.preview_initial(&[2]).unwrap(), true, false)
        .unwrap()
        .unwrap();
    ViewerCase::open(verify_initial(&initial).unwrap()).unwrap()
}

#[test]
fn log_create_open_and_close_carry_mode_and_duration() {
    let _serial = TEST_LOCK.lock();
    let temp = private_temp();
    let path = temp.path().join("source.db");
    let ((), events) = capture(|| {
        Vault::create(&path, Mode::Source, phrase(), phrase())
            .unwrap()
            .lock();
        Vault::unlock(&path, Mode::Source, phrase()).unwrap().lock();
    });
    assert_clean(&events);
    assert_eq!(at_level(&events, "WARN") + at_level(&events, "ERROR"), 0);
    let created = named(&events, "vault.create");
    assert_eq!(created.len(), 1);
    assert_eq!(created[0]["level"], "INFO");
    assert_eq!(created[0]["mode"], "source");
    assert_eq!(created[0]["schema_to"], 3);
    assert!(created[0]["duration_ms"].is_u64());
    // Un almacén nuevo se construye desde el esquema 1.
    let migrated = named(&events, "vault.migrate");
    assert_eq!(migrated.len(), 1);
    assert_eq!(migrated[0]["schema_from"], 1);
    let opened = named(&events, "vault.open");
    assert_eq!(opened.len(), 1);
    assert_eq!(opened[0]["level"], "INFO");
    assert_eq!(opened[0]["mode"], "source");
    assert_eq!(opened[0]["version"], 3);
    assert!(opened[0]["duration_ms"].is_u64());
    let closed = named(&events, "vault.close");
    assert_eq!(closed.len(), 2, "un cierre por almacén, sin duplicar");
    for event in closed {
        assert_eq!(event["level"], "INFO");
        assert_eq!(event["mode"], "source");
        let mut keys: Vec<&str> = event
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        keys.sort_unstable();
        assert_eq!(
            keys,
            [
                "component",
                "environment",
                "event_name",
                "level",
                "message",
                "mode",
                "service",
                "timestamp"
            ]
        );
    }
    let order: Vec<&str> = events
        .iter()
        .filter_map(|e| e["event_name"].as_str())
        .filter(|name| matches!(*name, "vault.create" | "vault.open" | "vault.close"))
        .collect();
    assert_eq!(
        order,
        ["vault.create", "vault.close", "vault.open", "vault.close"]
    );
}

#[test]
fn log_wrong_phrase_is_a_warning_and_never_an_error() {
    let _serial = TEST_LOCK.lock();
    let temp = private_temp();
    let path = temp.path().join("source.db");
    Vault::create(&path, Mode::Source, phrase(), phrase())
        .unwrap()
        .lock();
    let (result, events) = capture(|| {
        Vault::unlock(
            &path,
            Mode::Source,
            Zeroizing::new("otra frase sintética incorrecta".into()),
        )
        .map(|_| ())
    });
    assert_eq!(result, Err(VaultError::Open));
    assert_clean(&events);
    let rejected = named(&events, "vault.key_rejected");
    assert_eq!(rejected.len(), 1);
    assert_eq!(rejected[0]["level"], "WARN");
    assert_eq!(rejected[0]["mode"], "source");
    assert_eq!(rejected[0]["error_code"], "VAULT_OPEN");
    assert_eq!(rejected[0]["error_type"], "NotADatabase");
    assert_eq!(events.len(), 1, "un único evento por el fallo: {events:?}");
    assert_eq!(at_level(&events, "ERROR"), 0);
    assert!(named(&events, "vault.open").is_empty());
    // Un almacén que no llegó a abrirse no anuncia su cierre.
    assert!(named(&events, "vault.close").is_empty());
}

#[test]
fn log_rejections_lock_contention_mode_and_insecure_parent() {
    let _serial = TEST_LOCK.lock();
    let temp = private_temp();
    let path = temp.path().join("source.db");
    let mut vault = Vault::create(&path, Mode::Source, phrase(), phrase()).unwrap();
    let (result, events) = capture(|| Vault::unlock(&path, Mode::Source, phrase()).map(|_| ()));
    assert_eq!(result, Err(VaultError::Locked));
    assert_clean(&events);
    assert_eq!(events.len(), 1);
    let contention = named(&events, "vault.lock_contention");
    assert_eq!(contention[0]["level"], "WARN");
    assert_eq!(contention[0]["reason"], "held");
    assert_eq!(contention[0]["error_code"], "VAULT_LOCKED");
    assert_eq!(contention[0]["error_type"], "WouldBlock");

    let ((), events) = capture(|| {
        assert_eq!(vault.require(Mode::Viewer), Err(VaultError::Mode));
        assert_eq!(vault.delete_case("ausente", false), Err(VaultError::Write));
        assert!(vault.load_source("ausente").is_err());
        vault.delete_case("ausente", true).unwrap();
        assert!(vault.list_cases(0).unwrap().is_empty());
    });
    assert_clean(&events);
    assert_eq!(at_level(&events, "ERROR"), 0);
    let mismatch = named(&events, "vault.mode_mismatch");
    assert_eq!(mismatch[0]["level"], "WARN");
    assert_eq!(mismatch[0]["mode"], "source");
    assert_eq!(named(&events, "case.delete_refused")[0]["confirmed"], false);
    // Cargar y borrar un caso ausente: dos avisos y ningún borrado anunciado.
    let absent = named(&events, "case.not_found");
    assert_eq!(absent.len(), 2);
    assert_eq!(absent[0]["level"], "WARN");
    assert_eq!(absent[1]["level"], "WARN");
    assert_eq!(absent[1]["step"], "delete");
    assert!(named(&events, "case.delete").is_empty());
    assert_eq!(at_level(&events, "INFO"), 0);
    let listed = named(&events, "case.list");
    assert_eq!(listed[0]["level"], "TRACE");
    assert_eq!(listed[0]["count"], 0);
    vault.lock();

    let (result, events) = capture(|| {
        let short = Vault::create(
            &temp.path().join("otra.db"),
            Mode::Source,
            Zeroizing::new("corta".into()),
            phrase(),
        )
        .map(|_| ());
        assert_eq!(short, Err(VaultError::Phrase));
        assert_eq!(
            Vault::create(&path, Mode::Source, phrase(), phrase()).map(|_| ()),
            Err(VaultError::Exists)
        );
        assert_eq!(
            Vault::unlock(&temp.path().join("ausente.db"), Mode::Source, phrase()).map(|_| ()),
            Err(VaultError::Open)
        );
        Vault::unlock(&path, Mode::Viewer, phrase()).map(|_| ())
    });
    assert_eq!(result, Err(VaultError::Mode));
    assert_clean(&events);
    assert_eq!(events.len(), 4, "{events:?}");
    assert_eq!(at_level(&events, "WARN"), 4);
    let refused = named(&events, "vault.create_rejected");
    assert_eq!(refused[0]["error_code"], "VAULT_PHRASE");
    assert!(refused[0].get("error_type").is_none());
    assert_eq!(refused[1]["error_code"], "VAULT_EXISTS");
    assert_eq!(refused[1]["error_type"], "AlreadyExists");
    let rejected = named(&events, "vault.open_rejected");
    assert_eq!(rejected[0]["reason"], "metadata");
    assert_eq!(rejected[0]["error_type"], "NotFound");
    assert_eq!(rejected[1]["reason"], "mode");
    assert_eq!(rejected[1]["error_code"], "VAULT_MODE");
    assert_eq!(rejected[1]["mode"], "viewer");

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(temp.path(), std::fs::Permissions::from_mode(0o755)).unwrap();
        let (result, events) = capture(|| Vault::unlock(&path, Mode::Source, phrase()).map(|_| ()));
        assert_eq!(result, Err(VaultError::Open));
        assert_clean(&events);
        assert_eq!(events.len(), 1);
        let insecure = named(&events, "vault.parent_insecure");
        assert_eq!(insecure[0]["level"], "WARN");
        assert_eq!(insecure[0]["reason"], "permissions");
    }
}

#[test]
fn log_migration_reports_schema_versions() {
    let _serial = TEST_LOCK.lock();
    let temp = private_temp();
    let path = temp.path().join("viewer.db");
    let vault = Vault::create(&path, Mode::Viewer, phrase(), phrase()).unwrap();
    vault
        .connection
        .execute_batch("DROP TABLE outbox; PRAGMA user_version=2;")
        .unwrap();
    vault.lock();
    let (mut vault, events) = capture(|| Vault::unlock(&path, Mode::Viewer, phrase()).unwrap());
    assert_clean(&events);
    let migrated = named(&events, "vault.migrate");
    assert_eq!(migrated.len(), 1);
    assert_eq!(migrated[0]["level"], "INFO");
    assert_eq!(migrated[0]["schema_from"], 2);
    assert_eq!(migrated[0]["schema_to"], 3);
    assert!(migrated[0]["duration_ms"].is_u64());
    assert_eq!(named(&events, "vault.open")[0]["version"], 2);

    // Ya al día: no hay nada que anunciar.
    let (result, events) = capture(|| vault.migrate());
    assert_eq!(result, Ok(()));
    assert!(events.is_empty());

    // Migración imposible: la tabla ya existe y la transacción se revierte.
    vault
        .connection
        .execute_batch("PRAGMA user_version=1;")
        .unwrap();
    let (result, events) = capture(|| vault.migrate());
    assert_eq!(result, Err(VaultError::Write));
    assert_clean(&events);
    assert_eq!(events.len(), 1);
    let failed = named(&events, "vault.migrate_failed");
    assert_eq!(failed[0]["level"], "ERROR");
    assert_eq!(failed[0]["step"], "cases");
    assert_eq!(failed[0]["schema_from"], 1);
    assert_eq!(failed[0]["schema_to"], 3);
    assert_eq!(failed[0]["error_type"], "Unknown");
}

#[test]
fn log_stale_write_outbox_conflict_sql_failures_and_integrity() {
    let _serial = TEST_LOCK.lock();
    let temp = private_temp();
    let path = temp.path().join("viewer.db");
    let mut vault = Vault::create(&path, Mode::Viewer, phrase(), phrase()).unwrap();
    let viewer = synthetic_viewer();
    let id = viewer.receipt_id().to_owned();
    let id = id.as_str();
    let ((), events) = capture(|| vault.save_viewer(&viewer).unwrap());
    assert_clean(&events);
    let saved = named(&events, "vault.save");
    assert_eq!(saved[0]["level"], "DEBUG");
    assert_eq!(saved[0]["revision"], viewer.revision());
    assert!(saved[0]["bytes"].as_u64().unwrap() > 0);

    let mut first = vault.load_viewer(id).unwrap();
    let mut stale = vault.load_viewer(id).unwrap();
    first.make_request(1).unwrap();
    vault.save_viewer(&first).unwrap();
    stale.compare_receipt(id).unwrap();
    let (result, events) = capture(|| vault.save_viewer(&stale));
    assert_eq!(result, Err(VaultError::Write));
    assert_clean(&events);
    assert_eq!(events.len(), 1);
    let stale_write = named(&events, "vault.stale_write");
    assert_eq!(stale_write[0]["level"], "WARN");
    assert_eq!(stale_write[0]["revision"], stale.revision());
    assert_eq!(stale_write[0]["error_code"], "VAULT_WRITE");

    // Misma operación con otros bytes: conflicto de la salida reservada.
    let state = first.snapshot().unwrap();
    let (result, events) = capture(|| {
        vault
            .save(id, None, first.revision(), &state, Some(("op", b"uno")))
            .unwrap();
        vault.save(id, None, first.revision(), &state, Some(("op", b"dos")))
    });
    assert_eq!(result, Err(VaultError::Write));
    assert_clean(&events);
    let conflict = named(&events, "outbox.conflict");
    assert_eq!(conflict.len(), 1);
    assert_eq!(conflict[0]["level"], "ERROR");
    assert_eq!(at_level(&events, "ERROR"), 1);

    // Restricción incumplida: rechazo previsto, con el código de SQLite.
    vault.connection.execute_batch("CREATE TRIGGER synthetic_write_failure BEFORE UPDATE ON cases BEGIN SELECT RAISE(FAIL,'TEXTO_DEL_MOTOR'); END;").unwrap();
    first.compare_receipt(id).unwrap();
    let (result, events) = capture(|| vault.save_viewer(&first));
    assert_eq!(result, Err(VaultError::Write));
    assert_clean(&events);
    assert_eq!(events.len(), 1);
    let failed = named(&events, "vault.write_failed");
    assert_eq!(failed[0]["level"], "WARN");
    assert_eq!(failed[0]["step"], "write_case");
    assert_eq!(failed[0]["error_type"], "ConstraintViolation");
    assert!(!failed[0].to_string().contains("TEXTO_DEL_MOTOR"));
    vault
        .connection
        .execute_batch("DROP TRIGGER synthetic_write_failure;")
        .unwrap();

    // Disco lleno real: el código queda visible y es un error.
    let pages: u32 = vault
        .connection
        .query_row("PRAGMA page_count", [], |row| row.get(0))
        .unwrap();
    vault
        .connection
        .execute_batch(&format!(
            "CREATE TABLE probe(value BLOB NOT NULL); PRAGMA max_page_count={};",
            pages + 1
        ))
        .unwrap();
    let full = vault
        .connection
        .execute("INSERT INTO probe VALUES(zeroblob(4194304))", [])
        .unwrap_err();
    let (result, events) = capture(|| Failure::write("commit", &full).reported());
    assert_eq!(result, VaultError::Write);
    assert_clean(&events);
    assert_eq!(events[0]["level"], "ERROR");
    assert_eq!(events[0]["event_name"], "vault.write_failed");
    assert_eq!(events[0]["error_type"], "DiskFull");
    assert_eq!(events[0]["step"], "commit");

    // Integridad: revisión que no corresponde y estado ilegible.
    let (loaded, events) = capture(|| vault.load_viewer(id).map(|_| ()));
    assert_eq!(loaded, Ok(()));
    assert_eq!(named(&events, "case.load")[0]["level"], "DEBUG");
    assert_eq!(named(&events, "case.load")[0]["mode"], "viewer");
    vault
        .connection
        .execute(
            "UPDATE cases SET revision=revision+5 WHERE receipt_id=?1",
            [id],
        )
        .unwrap();
    let (result, events) = capture(|| vault.load_viewer(id).map(|_| ()));
    assert_eq!(result, Err(VaultError::Open));
    assert_clean(&events);
    assert_eq!(events.len(), 1);
    assert_eq!(events[0]["event_name"], "vault.integrity_failure");
    assert_eq!(events[0]["step"], "revision");
    vault
        .connection
        .execute("UPDATE cases SET state=x'00' WHERE receipt_id=?1", [id])
        .unwrap();
    let (result, events) = capture(|| vault.load_viewer(id).map(|_| ()));
    assert_eq!(result, Err(VaultError::Open));
    assert_clean(&events);
    assert_eq!(events.len(), 1);
    let integrity = named(&events, "vault.integrity_failure");
    assert_eq!(integrity[0]["level"], "DEBUG");
    assert_eq!(integrity[0]["step"], "restore");
    assert_eq!(integrity[0]["error_code"], "PROTO_FORMAT");
    for event in &events {
        assert!(!event.to_string().contains(id));
    }
}

/// Solo avisos y errores, de cualquier componente.
fn loud(events: &[Value]) -> Vec<&Value> {
    events
        .iter()
        .filter(|e| e["level"] == "WARN" || e["level"] == "ERROR")
        .collect()
}

#[test]
fn log_corrupted_stored_case_is_one_error_and_no_security_warning() {
    let _serial = TEST_LOCK.lock();
    use crate::FrozenLine;
    let temp = private_temp();
    // Lector: estado ilegible y entrega guardada con la firma alterada.
    let mut vault = Vault::create(
        &temp.path().join("viewer.db"),
        Mode::Viewer,
        phrase(),
        phrase(),
    )
    .unwrap();
    let case = synthetic_viewer();
    let id = case.receipt_id().to_owned();
    vault.save_viewer(&case).unwrap();
    let stored: Vec<u8> = vault
        .connection
        .query_row("SELECT state FROM cases", [], |r| r.get(0))
        .unwrap();
    let mut snapshot: Value = serde_json::from_slice(&stored).unwrap();
    let mut envelope: Value = serde_json::from_str(snapshot["initial"].as_str().unwrap()).unwrap();
    let delivery = envelope["delivery"].as_str().unwrap().to_owned();
    let cut = delivery.len() - 12;
    let flipped = if delivery.as_bytes()[cut] == b'A' {
        "B"
    } else {
        "A"
    };
    envelope["delivery"] = format!("{}{flipped}{}", &delivery[..cut], &delivery[cut + 1..]).into();
    snapshot["initial"] = serde_json::to_string(&envelope).unwrap().into();
    for (state, step, code) in [
        (vec![0], "snapshot_json", "PROTO_FORMAT"),
        (
            serde_json::to_vec(&snapshot).unwrap(),
            "initial_verify",
            "PROTO_SIGNATURE",
        ),
    ] {
        vault
            .connection
            .execute("UPDATE cases SET state=?1", [state])
            .unwrap();
        let (result, events) = capture_all(|| vault.load_viewer(&id).map(|_| ()));
        assert_eq!(result, Err(VaultError::Open), "{step}");
        let high = loud(&events);
        assert_eq!(high.len(), 1, "{step}: {high:?}");
        assert_eq!(high[0]["level"], "ERROR");
        assert_eq!(high[0]["event_name"], "case.restore_failed");
        assert_eq!(high[0]["step"], step);
        assert_eq!(high[0]["error_code"], code);
        let seen = named(&events, "vault.integrity_failure");
        assert_eq!(seen.len(), 1);
        assert_eq!(seen[0]["level"], "DEBUG");
        assert_eq!(seen[0]["error_code"], code);
        for rejected in named(&events, "signature.rejected") {
            assert_eq!(rejected["level"], "DEBUG");
        }
        assert!(named(&events, "case.load").is_empty());
    }
    vault.lock();

    // Fuente: la entrega inicial guardada deja de verificar.
    let mut vault = Vault::create(
        &temp.path().join("source.db"),
        Mode::Source,
        phrase(),
        phrase(),
    )
    .unwrap();
    let mut source = SourceCase::new(
        vec![FrozenLine {
            alias: "A".into(),
            text: "Uno ficticio".into(),
        }],
        "Prueba".into(),
    )
    .unwrap();
    source
        .decide(source.preview_initial(&[1]).unwrap(), true, true)
        .unwrap()
        .unwrap();
    let id = source.receipt_id().to_owned();
    vault.save_source(&source).unwrap();
    let stored: Vec<u8> = vault
        .connection
        .query_row("SELECT state FROM cases", [], |r| r.get(0))
        .unwrap();
    let mut snapshot: Value = serde_json::from_slice(&stored).unwrap();
    let initial = snapshot["initial"].as_str().unwrap().to_owned();
    let mut envelope: Value = serde_json::from_str(&initial).unwrap();
    let delivery = envelope["delivery"].as_str().unwrap().to_owned();
    let cut = delivery.len() - 12;
    let flipped = if delivery.as_bytes()[cut] == b'A' {
        "B"
    } else {
        "A"
    };
    envelope["delivery"] = format!("{}{flipped}{}", &delivery[..cut], &delivery[cut + 1..]).into();
    snapshot["initial"] = serde_json::to_string(&envelope).unwrap().into();
    vault
        .connection
        .execute(
            "UPDATE cases SET state=?1",
            [serde_json::to_vec(&snapshot).unwrap()],
        )
        .unwrap();
    let (result, events) = capture_all(|| vault.load_source(&id).map(|_| ()));
    assert_eq!(result, Err(VaultError::Open));
    let high = loud(&events);
    assert_eq!(high.len(), 1, "{high:?}");
    assert_eq!(high[0]["level"], "ERROR");
    assert_eq!(high[0]["event_name"], "case.restore_failed");
    assert_eq!(high[0]["component"], "source");
    let rejected = named(&events, "signature.rejected");
    assert!(!rejected.is_empty());
    assert!(rejected.iter().all(|e| e["level"] == "DEBUG"));
    // El almacén sigue siendo quien detecta lo que solo él puede ver.
    vault
        .connection
        .execute("UPDATE cases SET state=?1, revision=revision+5", [stored])
        .unwrap();
    let (result, events) = capture_all(|| vault.load_source(&id).map(|_| ()));
    assert_eq!(result, Err(VaultError::Open));
    let high = loud(&events);
    assert_eq!(high.len(), 1, "{high:?}");
    assert_eq!(high[0]["level"], "ERROR");
    assert_eq!(high[0]["event_name"], "vault.integrity_failure");
    assert_eq!(high[0]["step"], "revision");
}

#[test]
fn log_stored_request_failing_its_checks_is_one_error() {
    let _serial = TEST_LOCK.lock();
    use crate::app::{AppError, ExportResult, Output, make_request, retry_export};
    let temp = private_temp();
    let mut vault = Vault::create(
        &temp.path().join("viewer.db"),
        Mode::Viewer,
        phrase(),
        phrase(),
    )
    .unwrap();
    let case = synthetic_viewer();
    let id = case.receipt_id().to_owned();
    vault.save_viewer(&case).unwrap();
    let first = temp.path().join("request.slines");
    let ExportResult::Written { operation_id, .. } =
        make_request(&mut vault, &id, 1, Some(Output::File(&first))).unwrap()
    else {
        panic!("La petición debe quedar escrita");
    };
    let snapshot: Value = serde_json::from_slice(&case.snapshot().unwrap()).unwrap();
    let initial = snapshot["initial"].as_str().unwrap().as_bytes().to_vec();
    // Una petición válida para la misma posición, pero no la reservada.
    let mut other: Value = serde_json::from_slice(&std::fs::read(&first).unwrap()).unwrap();
    other["requestId"] = uuid::Uuid::new_v4().to_string().into();
    let other = serde_json::to_vec(&other).unwrap();
    for (bytes, step, error) in [
        (b"{}".to_vec(), "document", crate::Error::Format),
        (initial, "slot", crate::Error::Format),
        (other, "state", crate::Error::RequestMismatch),
    ] {
        vault
            .connection
            .execute("UPDATE outbox SET bytes=?1", [bytes])
            .unwrap();
        let copy = temp.path().join("copy.slines");
        let (result, events) =
            capture_all(|| retry_export(&mut vault, &id, &operation_id, Some(Output::File(&copy))));
        assert_eq!(result, Err(AppError::Protocol(error)), "{step}");
        assert!(!copy.exists());
        let high = loud(&events);
        assert_eq!(high.len(), 1, "{step}: {high:?}");
        assert_eq!(high[0]["level"], "ERROR");
        assert_eq!(high[0]["event_name"], "delivery.retry_mismatch");
        assert_eq!(high[0]["mode"], "viewer");
        assert_eq!(high[0]["step"], step);
        assert_eq!(high[0]["error_code"], error.code());
        for event in &events {
            assert!(!event.to_string().contains(&id));
            assert!(!event.to_string().contains("[redacted]"), "{event}");
        }
    }
}

#[test]
fn log_delete_announces_only_a_real_deletion() {
    let _serial = TEST_LOCK.lock();
    let temp = private_temp();
    let mut vault = Vault::create(
        &temp.path().join("viewer.db"),
        Mode::Viewer,
        phrase(),
        phrase(),
    )
    .unwrap();
    let case = synthetic_viewer();
    let id = case.receipt_id().to_owned();
    vault.save_viewer(&case).unwrap();
    let ((), events) = capture(|| vault.delete_case(&id, true).unwrap());
    assert_clean(&events);
    assert_eq!(events.len(), 1);
    assert_eq!(events[0]["event_name"], "case.delete");
    assert_eq!(events[0]["level"], "INFO");
    assert_eq!(events[0]["rows"], 1);
    assert_eq!(events[0]["confirmed"], true);
    // Repetirlo no borra nada y no lo anuncia.
    let ((), events) = capture(|| vault.delete_case(&id, true).unwrap());
    assert_clean(&events);
    assert_eq!(events.len(), 1);
    assert_eq!(events[0]["event_name"], "case.not_found");
    assert_eq!(events[0]["level"], "WARN");
    assert_eq!(events[0]["step"], "delete");
    assert!(!events[0].to_string().contains(&id));
}

#[test]
fn log_export_unmarked_and_tampered_outbox() {
    let _serial = TEST_LOCK.lock();
    use crate::FrozenLine;
    use crate::app::{ExportResult, Output, commit_initial, retry_export};
    let temp = private_temp();
    let mut vault = Vault::create(
        &temp.path().join("source.db"),
        Mode::Source,
        phrase(),
        phrase(),
    )
    .unwrap();
    let draft = SourceCase::new(
        vec![
            FrozenLine {
                alias: "A".into(),
                text: "Uno ficticio".into(),
            },
            FrozenLine {
                alias: "B".into(),
                text: "Dos ficticio".into(),
            },
        ],
        "Prueba".into(),
    )
    .unwrap();
    let preview = draft.preview_initial(&[2]).unwrap();
    // El archivo se escribe pero la anotación falla: queda pendiente.
    vault.connection.execute_batch("CREATE TRIGGER synthetic_mark_failure BEFORE UPDATE ON outbox BEGIN SELECT RAISE(FAIL,'synthetic'); END;").unwrap();
    let first = temp.path().join("initial.slines");
    let (result, events) = capture(|| {
        commit_initial(
            &mut vault,
            draft,
            preview,
            Some(Output::File(&first)),
            false,
        )
        .unwrap()
    });
    let ExportResult::Pending { receipt_id: id, .. } = result else {
        panic!("La salida debe quedar pendiente");
    };
    assert!(first.exists());
    assert_clean(&events);
    let pending = named(&events, "delivery.pending");
    assert_eq!(pending.len(), 1);
    assert_eq!(pending[0]["level"], "WARN");
    assert_eq!(pending[0]["step"], "mark_written");
    assert_eq!(pending[0]["error_code"], "VAULT_WRITE");
    let cause = named(&events, "vault.write_failed");
    assert_eq!(cause.len(), 1);
    assert_eq!(cause[0]["step"], "mark_written");
    assert_eq!(cause[0]["error_type"], "ConstraintViolation");
    assert_eq!(named(&events, "delivery.initial")[0]["result"], "pending");
    assert!(named(&events, "delivery.written").is_empty());
    vault
        .connection
        .execute_batch("DROP TRIGGER synthetic_mark_failure;")
        .unwrap();

    // La salida reservada ya no es la que el caso emitiría: defecto de integridad.
    vault
        .connection
        .execute("UPDATE outbox SET bytes=x'7b7d'", [])
        .unwrap();
    let copy = temp.path().join("copy.slines");
    let (result, events) =
        capture(|| retry_export(&mut vault, &id, "initial", Some(Output::File(&copy))));
    assert_eq!(
        result,
        Err(crate::app::AppError::Protocol(crate::Error::Profile))
    );
    assert!(!copy.exists());
    assert_clean(&events);
    let mismatch = named(&events, "delivery.retry_mismatch");
    assert_eq!(mismatch.len(), 1);
    assert_eq!(mismatch[0]["level"], "ERROR");
    assert_eq!(mismatch[0]["mode"], "source");
    assert_eq!(mismatch[0]["step"], "state");
    assert_eq!(mismatch[0]["error_code"], "PROTO_PROFILE");
    assert_eq!(at_level(&events, "ERROR"), 1);
    assert!(named(&events, "delivery.retry").is_empty());
    for event in &events {
        assert!(!event.to_string().contains(&id));
    }
}
