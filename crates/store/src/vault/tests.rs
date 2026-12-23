use super::*;
use crate::test_support::TEST_LOCK;
use crate::tests::compose::ByStoredText as _;
use crate::tests::compose::save_raw_output;
use sealedlines_app::ports::Cases as _;
use sealedlines_app::{AppError, Confirmation};
use sealedlines_protocol::{Comparison, Decision, transcript::Confirmations};
use sealedlines_protocol::{SourceCase, ViewerCase, test_support::SystemTimed as _};
use std::path::Path;
use zeroize::Zeroizing;
/// Aprobar una vista que no deja todo el tramo a la vista.
const APPROVE: Decision = Decision::Approve { confirm_all: false };
/// Aprobar confirmando que todo el tramo quedará visible.
const APPROVE_ALL: Decision = Decision::Approve { confirm_all: true };
impl Vault {
    /// Versión de SQLCipher que informa el motor.
    pub(crate) fn cipher_version(&self) -> String {
        self.connection
            .pragma_query_value(None, "cipher_version", |r| r.get(0))
            .unwrap_or_default()
    }
    /// Cierra el almacén y suelta el bloqueo de sesión.
    pub(crate) fn lock(self) {
        drop(self);
    }
}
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

fn frozen(rows: &[(&str, &str)]) -> Vec<sealedlines_protocol::FrozenLine> {
    rows.iter()
        .map(|(alias, text)| sealedlines_protocol::FrozenLine {
            alias: (*alias).into(),
            text: (*text).into(),
        })
        .collect()
}
fn user_version(vault: &Vault) -> u32 {
    vault
        .connection
        .pragma_query_value(None, "user_version", |r| r.get::<_, u32>(0))
        .unwrap()
}
fn persistence_case() -> SourceCase {
    SourceCase::new(
        frozen(&[
            ("A", "PRIVADO_PERSISTENCIA"),
            ("A", "Contexto ficticio"),
            ("B", "Mensaje ficticio"),
        ]),
        "DESTINO_PRIVADO".into(),
    )
    .unwrap()
}
/// Tercera sesión: la ampliación ya aplicada sigue ahí y cada almacén borra lo suyo.
fn assert_grant_survives_reopen(source_path: &Path, viewer_path: &Path, id: &str, grant: &[u8]) {
    use sealedlines_protocol::{ImportResult, VisibleLine};
    let mut source_vault = Vault::unlock(source_path, Mode::Source, phrase()).unwrap();
    let viewer_vault = Vault::unlock(viewer_path, Mode::Viewer, phrase()).unwrap();
    let mut viewer = viewer_vault.load_viewer(id).unwrap();
    assert_eq!(viewer.incorporate(grant), Ok(ImportResult::AlreadyApplied));
    assert!(matches!(
        viewer.visible_lines()[0],
        VisibleLine::Private { position: 1 }
    ));
    assert!(
        matches!(&viewer.visible_lines()[1],VisibleLine::Revealed {position:2,text,..} if text=="Contexto ficticio")
    );
    assert_eq!(viewer.receipt_id(), id);
    source_vault.delete_case_with(id, true).unwrap();
    assert!(source_vault.load_source(id).is_err());
    assert_eq!(viewer_vault.load_viewer(id).unwrap().receipt_id(), id);
}
fn assert_no_plaintext_on_disk(paths: [&Path; 2]) {
    for path in paths {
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
fn v03_v05_v19_v26_v27_two_vaults_reopen_and_continue_same_receipt() {
    let _serial = TEST_LOCK.lock();
    use sealedlines_protocol::{Comparison, ImportResult, verify_initial};
    let temp = private_temp();
    let source_path = temp.path().join("source.db");
    let viewer_path = temp.path().join("viewer.db");
    let mut source_vault = Vault::create(&source_path, Mode::Source, phrase(), phrase()).unwrap();
    let mut viewer_vault = Vault::create(&viewer_path, Mode::Viewer, phrase(), phrase()).unwrap();
    let mut source = persistence_case();
    let initial = source
        .decide_now(source.preview_initial_now(&[3]).unwrap(), APPROVE)
        .unwrap()
        .unwrap();
    source_vault.save_source(&source, None).unwrap();
    let mut viewer = ViewerCase::open(verify_initial(&initial).unwrap()).unwrap();
    viewer_vault.save_viewer(&viewer, None).unwrap();
    let id = viewer.receipt_id().to_owned();
    viewer.compare_receipt(&id).unwrap();
    viewer_vault.save_viewer(&viewer, None).unwrap();
    let request = viewer.make_request(2).unwrap();
    viewer_vault.save_viewer(&viewer, None).unwrap();
    assert!(matches!(
        source_vault.save_viewer(&viewer, None),
        Err(VaultError::Mode)
    ));
    assert!(matches!(
        viewer_vault.save_source(&source, None),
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
        .decide_now(source.preview_request_now(&request).unwrap(), APPROVE)
        .unwrap()
        .unwrap();
    source_vault.save_source(&source, None).unwrap();
    assert_eq!(viewer.incorporate(&grant), Ok(ImportResult::Applied));
    viewer_vault.save_viewer(&viewer, None).unwrap();
    drop(viewer);
    drop(source);
    source_vault.lock();
    viewer_vault.lock();
    assert_grant_survives_reopen(&source_path, &viewer_path, &id, &grant);
    assert_no_plaintext_on_disk([&source_path, &viewer_path]);
}

/// Almacén del lector recién creado con un expediente sintético guardado.
fn viewer_vault(path: &Path) -> (Vault, ViewerCase) {
    let mut vault = Vault::create(path, Mode::Viewer, phrase(), phrase()).unwrap();
    let viewer = synthetic_viewer();
    vault.save_viewer(&viewer, None).unwrap();
    (vault, viewer)
}
/// Cotejo guardado del expediente `id`.
fn stored_comparison(vault: &Vault, id: &str) -> Comparison {
    vault.load_viewer(id).unwrap().comparison()
}

#[test]
fn v19_stale_write_is_refused_and_keeps_the_stored_case() {
    let _serial = TEST_LOCK.lock();
    let temp = private_temp();
    let (mut vault, viewer) = viewer_vault(&temp.path().join("viewer.db"));
    let id = viewer.receipt_id();
    let mut first = vault.load_viewer(id).unwrap();
    let mut stale = vault.load_viewer(id).unwrap();
    first.make_request(1).unwrap();
    vault.save_viewer(&first, None).unwrap();
    stale.compare_receipt(id).unwrap();
    assert!(matches!(
        vault.save_viewer(&stale, None),
        Err(VaultError::Write)
    ));
    assert_eq!(stored_comparison(&vault, id), Comparison::Pending);
}

#[test]
fn v20_failed_write_rolls_back_and_keeps_the_stored_case() {
    let _serial = TEST_LOCK.lock();
    let temp = private_temp();
    let (mut vault, viewer) = viewer_vault(&temp.path().join("viewer.db"));
    let id = viewer.receipt_id();
    let mut first = vault.load_viewer(id).unwrap();
    first.make_request(1).unwrap();
    vault.save_viewer(&first, None).unwrap();
    vault.connection.execute_batch("CREATE TRIGGER synthetic_write_failure BEFORE UPDATE ON cases BEGIN SELECT RAISE(FAIL,'synthetic'); END;").unwrap();
    first.compare_receipt(id).unwrap();
    assert!(matches!(
        vault.save_viewer(&first, None),
        Err(VaultError::Write)
    ));
    assert_eq!(stored_comparison(&vault, id), Comparison::Pending);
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
    vault.migrate().unwrap();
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
    assert!(matches!(vault.migrate(), Err(VaultError::Write)));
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

const CUT_MARKER: &str = "MARCADOR_FICTICIO_DE_CORTE_7842";

/// Proceso hijo: deja una transacción a medias o confirmada y espera a que lo maten.
fn hold_transaction_until_killed(directory: &Path) -> ! {
    let mut vault = Vault::unlock(&directory.join("cut.db"), Mode::Source, phrase()).unwrap();
    vault
        .connection
        .execute_batch("PRAGMA cache_size=2")
        .unwrap();
    let tx = vault.connection.transaction().unwrap();
    tx.execute(
        "INSERT INTO crash_probe VALUES(?1)",
        [CUT_MARKER.repeat(40000)],
    )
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
fn spawn_cut_child(directory: &Path, phase: &str) -> std::process::Child {
    std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "vault::tests::v19_v21_process_cut_encrypted_journal_and_full_database",
            "--nocapture",
        ])
        .env("SEALEDLINES_CRASH_TEST", directory)
        .env("SEALEDLINES_CRASH_PHASE", phase)
        .spawn()
        .unwrap()
}
fn wait_for_cut_point(child: &mut std::process::Child, ready: &Path) {
    use std::time::{Duration, Instant};
    let deadline = Instant::now() + Duration::from_secs(30);
    while !ready.exists() {
        if child.try_wait().unwrap().is_some() || Instant::now() > deadline {
            let _ = child.kill();
            let _ = child.wait();
            panic!("El proceso de ensayo no llegó al punto de corte");
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}
/// Ningún archivo de la carpeta contiene el marcador en claro. Devuelve si
/// había un diario de transacción.
fn assert_marker_never_on_disk(directory: &Path) -> bool {
    let mut found_journal = false;
    for entry in std::fs::read_dir(directory).unwrap() {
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
                .windows(CUT_MARKER.len())
                .any(|part| part == CUT_MARKER.as_bytes())
        );
        found_journal |= entry.file_name().to_string_lossy().ends_with("-journal");
    }
    found_journal
}
fn probe_rows(vault: &Vault) -> i64 {
    vault
        .connection
        .query_row("SELECT count(*) FROM crash_probe", [], |row| {
            row.get::<_, i64>(0)
        })
        .unwrap()
}
/// Una base llena rechaza la escritura y, al reabrir, conserva lo confirmado.
fn assert_full_database_keeps_committed_rows(path: &Path) {
    let mut vault = Vault::unlock(path, Mode::Source, phrase()).unwrap();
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
    let vault = Vault::unlock(path, Mode::Source, phrase()).unwrap();
    assert_eq!(probe_rows(&vault), 1);
}

#[test]
fn v19_v21_process_cut_encrypted_journal_and_full_database() {
    if let Ok(directory) = std::env::var("SEALEDLINES_CRASH_TEST") {
        hold_transaction_until_killed(Path::new(&directory));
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
        let mut child = spawn_cut_child(temp.path(), phase);
        wait_for_cut_point(&mut child, &temp.path().join("ready"));
        let found_journal = assert_marker_never_on_disk(temp.path());
        if phase == "before" {
            assert!(found_journal);
        }
        child.kill().unwrap();
        child.wait().unwrap();
        std::fs::remove_file(temp.path().join("ready")).unwrap();
        let vault = Vault::unlock(&path, Mode::Source, phrase()).unwrap();
        assert_eq!(probe_rows(&vault), expected);
        assert_eq!(
            vault
                .connection
                .query_row("PRAGMA integrity_check", [], |row| row.get::<_, String>(0))
                .unwrap(),
            "ok"
        );
        vault.lock();
    }
    assert_full_database_keeps_committed_rows(&path);
}

/// Proceso reiniciado: continúa el caso guardado con una ampliación.
fn continue_case_after_restart(directory: &Path) {
    let mut source_vault =
        Vault::unlock(&directory.join("source.db"), Mode::Source, phrase()).unwrap();
    let mut viewer_vault =
        Vault::unlock(&directory.join("viewer.db"), Mode::Viewer, phrase()).unwrap();
    let id = viewer_vault.list_cases(0).unwrap().remove(0);
    let mut source = source_vault.load_source(&id).unwrap();
    let mut viewer = viewer_vault.load_viewer(&id).unwrap();
    let request = viewer.make_request(2).unwrap();
    let grant = source
        .decide_now(source.preview_request_now(&request).unwrap(), APPROVE)
        .unwrap()
        .unwrap();
    source_vault.save_source(&source, None).unwrap();
    assert_eq!(
        viewer.incorporate(&grant),
        Ok(sealedlines_protocol::ImportResult::Applied)
    );
    viewer_vault.save_viewer(&viewer, None).unwrap();
}
fn imported_rows() -> Vec<sealedlines_protocol::FrozenLine> {
    let session = sealedlines_protocol::transcript::ImportSession::parse(include_bytes!(
        "../../../../examples/whatsapp/android.txt"
    ))
    .unwrap();
    let mut session = session;
    let review = session.review_range(2, 4).unwrap();
    session.accept(&review, Confirmations::ALL).unwrap()
}
fn rerun_restart_test_in_new_process(directory: &Path) -> std::process::Output {
    std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "vault::tests::v05_process_restart",
            "--nocapture",
        ])
        .env("SEALEDLINES_TEST_RESTART_DIR", directory)
        .output()
        .unwrap()
}

#[test]
fn v05_process_restart() {
    let _serial = TEST_LOCK.lock();
    use sealedlines_protocol::{VisibleLine, verify_initial};
    if let Some(directory) = std::env::var_os("SEALEDLINES_TEST_RESTART_DIR") {
        continue_case_after_restart(&std::path::PathBuf::from(directory));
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
    let rows = imported_rows();
    let mut source = SourceCase::new(rows, "Destinatario ficticio".into()).unwrap();
    let initial = source
        .decide_now(source.preview_initial_now(&[3]).unwrap(), APPROVE)
        .unwrap()
        .unwrap();
    source_vault.save_source(&source, None).unwrap();
    let mut viewer = ViewerCase::open(verify_initial(&initial).unwrap()).unwrap();
    let id = viewer.receipt_id().to_owned();
    viewer_vault.save_viewer(&viewer, None).unwrap();
    viewer.make_request(2).unwrap();
    viewer_vault.save_viewer(&viewer, None).unwrap();
    drop(viewer);
    drop(source);
    source_vault.lock();
    viewer_vault.lock();
    let result = rerun_restart_test_in_new_process(temp.path());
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
fn synthetic_source() -> SourceCase {
    SourceCase::new(
        frozen(&[("A", "Uno ficticio"), ("B", "Dos ficticio")]),
        "Prueba".into(),
    )
    .unwrap()
}
fn synthetic_viewer() -> ViewerCase {
    let mut source = synthetic_source();
    let initial = source
        .decide_now(source.preview_initial_now(&[2]).unwrap(), APPROVE)
        .unwrap()
        .unwrap();
    ViewerCase::open(sealedlines_protocol::verify_initial(&initial).unwrap()).unwrap()
}
fn sorted_keys(event: &Value) -> Vec<&str> {
    let mut keys: Vec<&str> = event
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    keys.sort_unstable();
    keys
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
        assert_eq!(
            sorted_keys(event),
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

fn assert_lock_contention_logged(path: &Path) {
    let (result, events) = capture(|| Vault::unlock(path, Mode::Source, phrase()).map(|_| ()));
    assert_eq!(result, Err(VaultError::Locked));
    assert_clean(&events);
    assert_eq!(events.len(), 1);
    let contention = named(&events, "vault.lock_contention");
    assert_eq!(contention[0]["level"], "WARN");
    assert_eq!(contention[0]["reason"], "held");
    assert_eq!(contention[0]["error_code"], "VAULT_LOCKED");
    assert_eq!(contention[0]["error_type"], "WouldBlock");
}
fn assert_mode_mismatch_and_absent_case_logged(vault: &mut Vault) {
    let ((), events) = capture(|| {
        assert_eq!(vault.require(Mode::Viewer), Err(VaultError::Mode));
        assert_eq!(
            vault.delete_case_with("ausente", false),
            Err(AppError::Unconfirmed(Confirmation::DeleteCase))
        );
        assert!(vault.load_source("ausente").is_err());
        vault.delete_case_with("ausente", true).unwrap();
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
}
fn assert_create_and_open_rejections_logged(root: &Path, path: &Path) {
    let (result, events) = capture(|| {
        let short = Vault::create(
            &root.join("otra.db"),
            Mode::Source,
            Zeroizing::new("corta".into()),
            phrase(),
        )
        .map(|_| ());
        assert_eq!(short, Err(VaultError::Phrase));
        assert_eq!(
            Vault::create(path, Mode::Source, phrase(), phrase()).map(|_| ()),
            Err(VaultError::Exists)
        );
        assert_eq!(
            Vault::unlock(&root.join("ausente.db"), Mode::Source, phrase()).map(|_| ()),
            Err(VaultError::Open)
        );
        Vault::unlock(path, Mode::Viewer, phrase()).map(|_| ())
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
}
#[cfg(unix)]
fn assert_insecure_parent_logged(root: &Path, path: &Path) {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(root, std::fs::Permissions::from_mode(0o755)).unwrap();
    let (result, events) = capture(|| Vault::unlock(path, Mode::Source, phrase()).map(|_| ()));
    assert_eq!(result, Err(VaultError::Open));
    assert_clean(&events);
    assert_eq!(events.len(), 1);
    let insecure = named(&events, "vault.parent_insecure");
    assert_eq!(insecure[0]["level"], "WARN");
    assert_eq!(insecure[0]["reason"], "permissions");
}

/// Directorio privado con un almacén de la fuente recién creado y abierto.
fn source_vault() -> (tempfile::TempDir, std::path::PathBuf, Vault) {
    let temp = private_temp();
    let path = temp.path().join("source.db");
    let vault = Vault::create(&path, Mode::Source, phrase(), phrase()).unwrap();
    (temp, path, vault)
}

#[test]
fn log_lock_contention_is_one_warning() {
    let _serial = TEST_LOCK.lock();
    let (_temp, path, _vault) = source_vault();
    assert_lock_contention_logged(&path);
}

#[test]
fn log_mode_mismatch_and_absent_case_are_warnings() {
    let _serial = TEST_LOCK.lock();
    let (_temp, _path, mut vault) = source_vault();
    assert_mode_mismatch_and_absent_case_logged(&mut vault);
}

#[test]
fn log_create_and_open_rejections_name_their_reason() {
    let _serial = TEST_LOCK.lock();
    let (temp, path, vault) = source_vault();
    vault.lock();
    assert_create_and_open_rejections_logged(temp.path(), &path);
}

#[cfg(unix)]
#[test]
fn log_insecure_parent_is_refused_with_its_reason() {
    let _serial = TEST_LOCK.lock();
    let (temp, path, vault) = source_vault();
    vault.lock();
    assert_insecure_parent_logged(temp.path(), &path);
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

fn assert_save_logged(vault: &mut Vault, viewer: &ViewerCase) {
    let ((), events) = capture(|| vault.save_viewer(viewer, None).unwrap());
    assert_clean(&events);
    let saved = named(&events, "vault.save");
    assert_eq!(saved[0]["level"], "DEBUG");
    assert_eq!(saved[0]["revision"], viewer.revision());
    assert!(saved[0]["bytes"].as_u64().unwrap() > 0);
}
/// Devuelve la copia del caso que sí llegó a guardarse.
fn assert_stale_write_logged(vault: &mut Vault, id: &str) -> ViewerCase {
    let mut first = vault.load_viewer(id).unwrap();
    let mut stale = vault.load_viewer(id).unwrap();
    first.make_request(1).unwrap();
    vault.save_viewer(&first, None).unwrap();
    stale.compare_receipt(id).unwrap();
    let (result, events) = capture(|| vault.save_viewer(&stale, None));
    assert_eq!(result, Err(VaultError::Write));
    assert_clean(&events);
    assert_eq!(events.len(), 1);
    let stale_write = named(&events, "vault.stale_write");
    assert_eq!(stale_write[0]["level"], "WARN");
    assert_eq!(stale_write[0]["revision"], stale.revision());
    assert_eq!(stale_write[0]["error_code"], "VAULT_WRITE");
    first
}
/// Misma operación con otros bytes: conflicto de la salida reservada.
fn assert_outbox_conflict_logged(vault: &mut Vault, id: &str, first: &ViewerCase) {
    assert_eq!(id, first.receipt_id());
    let (result, events) = capture(|| {
        save_raw_output(vault, first, "op", b"uno").unwrap();
        save_raw_output(vault, first, "op", b"dos")
    });
    assert_eq!(result, Err(VaultError::Write));
    assert_clean(&events);
    let conflict = named(&events, "outbox.conflict");
    assert_eq!(conflict.len(), 1);
    assert_eq!(conflict[0]["level"], "ERROR");
    assert_eq!(at_level(&events, "ERROR"), 1);
}
/// Restricción incumplida: rechazo previsto, con el código de SQLite.
fn assert_constraint_violation_logged(vault: &mut Vault, id: &str, first: &mut ViewerCase) {
    vault.connection.execute_batch("CREATE TRIGGER synthetic_write_failure BEFORE UPDATE ON cases BEGIN SELECT RAISE(FAIL,'TEXTO_DEL_MOTOR'); END;").unwrap();
    first.compare_receipt(id).unwrap();
    let (result, events) = capture(|| vault.save_viewer(first, None));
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
}
/// Disco lleno real: el código queda visible y es un error.
fn assert_disk_full_logged(vault: &Vault) {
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
}
/// Integridad: revisión que no corresponde y estado ilegible.
fn assert_integrity_failures_logged(vault: &Vault, id: &str) {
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

/// Hasta dónde llega la preparación de una prueba de registro del almacén
/// del lector. Cada paso deja el estado del que parte el siguiente.
#[derive(Clone, Copy, PartialEq, PartialOrd)]
enum Stage {
    Saved,
    StaleWrite,
    OutboxConflict,
    ConstraintViolation,
    DiskFull,
    Integrity,
}

/// Recorre los pasos en orden hasta `last`, comprobando el registro de cada
/// uno. La prueba que nombra un paso es la que responde de él.
fn log_viewer_vault_up_to(last: Stage) {
    let _serial = TEST_LOCK.lock();
    let temp = private_temp();
    let path = temp.path().join("viewer.db");
    let mut vault = Vault::create(&path, Mode::Viewer, phrase(), phrase()).unwrap();
    let viewer = synthetic_viewer();
    let id = viewer.receipt_id().to_owned();
    let id = id.as_str();
    assert_save_logged(&mut vault, &viewer);
    if last < Stage::StaleWrite {
        return;
    }
    let mut first = assert_stale_write_logged(&mut vault, id);
    if last < Stage::OutboxConflict {
        return;
    }
    assert_outbox_conflict_logged(&mut vault, id, &first);
    if last < Stage::ConstraintViolation {
        return;
    }
    assert_constraint_violation_logged(&mut vault, id, &mut first);
    if last < Stage::DiskFull {
        return;
    }
    assert_disk_full_logged(&vault);
    if last < Stage::Integrity {
        return;
    }
    assert_integrity_failures_logged(&vault, id);
}

#[test]
fn log_save_is_one_debug_event() {
    log_viewer_vault_up_to(Stage::Saved);
}
#[test]
fn log_stale_write_is_a_warning() {
    log_viewer_vault_up_to(Stage::StaleWrite);
}
#[test]
fn log_outbox_conflict_is_an_error() {
    log_viewer_vault_up_to(Stage::OutboxConflict);
}
#[test]
fn log_constraint_violation_is_a_warning_with_its_sql_code() {
    log_viewer_vault_up_to(Stage::ConstraintViolation);
}
#[test]
fn log_disk_full_is_an_error_with_its_sql_code() {
    log_viewer_vault_up_to(Stage::DiskFull);
}
#[test]
fn log_integrity_failures_name_the_failed_step() {
    log_viewer_vault_up_to(Stage::Integrity);
}

/// Solo avisos y errores, de cualquier componente.
fn loud(events: &[Value]) -> Vec<&Value> {
    events
        .iter()
        .filter(|e| e["level"] == "WARN" || e["level"] == "ERROR")
        .collect()
}

fn stored_state(vault: &Vault) -> Vec<u8> {
    vault
        .connection
        .query_row("SELECT state FROM cases", [], |r| r.get(0))
        .unwrap()
}
/// El mismo estado guardado, con un carácter de la firma de la entrega cambiado.
fn with_altered_signature(stored: &[u8]) -> Vec<u8> {
    let mut snapshot: Value = serde_json::from_slice(stored).unwrap();
    let initial = snapshot["initial"].as_str().unwrap().to_owned();
    let mut envelope: Value = serde_json::from_str(&initial).unwrap();
    let delivery = envelope["delivery"].as_str().unwrap().to_owned();
    let cut = delivery.len() - 12;
    let flipped = if delivery.as_bytes()[cut] == b'A' {
        "B"
    } else {
        "A"
    };
    let (before, after) = delivery.split_at(cut);
    let after: String = after.chars().skip(1).collect();
    envelope["delivery"] = format!("{before}{flipped}{after}").into();
    snapshot["initial"] = serde_json::to_string(&envelope).unwrap().into();
    serde_json::to_vec(&snapshot).unwrap()
}
/// Lector: estado ilegible y entrega guardada con la firma alterada.
fn assert_corrupted_viewer_case_logged(root: &Path) {
    let mut vault =
        Vault::create(&root.join("viewer.db"), Mode::Viewer, phrase(), phrase()).unwrap();
    let case = synthetic_viewer();
    let id = case.receipt_id().to_owned();
    vault.save_viewer(&case, None).unwrap();
    let altered = with_altered_signature(&stored_state(&vault));
    for (state, step, code) in [
        (vec![0], "snapshot_json", "PROTO_FORMAT"),
        (altered, "initial_verify", "PROTO_SIGNATURE"),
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
}
/// Fuente: la entrega inicial guardada deja de verificar.
fn assert_corrupted_source_case_logged(root: &Path) {
    let mut vault =
        Vault::create(&root.join("source.db"), Mode::Source, phrase(), phrase()).unwrap();
    let mut source = SourceCase::new(frozen(&[("A", "Uno ficticio")]), "Prueba".into()).unwrap();
    source
        .decide_now(source.preview_initial_now(&[1]).unwrap(), APPROVE_ALL)
        .unwrap()
        .unwrap();
    let id = source.receipt_id().to_owned();
    vault.save_source(&source, None).unwrap();
    let stored = stored_state(&vault);
    vault
        .connection
        .execute(
            "UPDATE cases SET state=?1",
            [with_altered_signature(&stored)],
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
fn log_corrupted_stored_case_is_one_error_and_no_security_warning() {
    let _serial = TEST_LOCK.lock();
    let temp = private_temp();
    assert_corrupted_viewer_case_logged(temp.path());
    assert_corrupted_source_case_logged(temp.path());
}

#[test]
fn log_stored_request_failing_its_checks_is_one_error() {
    let _serial = TEST_LOCK.lock();
    use crate::tests::compose::{make_request, retry_export};
    use sealedlines_app::{AppError, ExportResult, Output};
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
    vault.save_viewer(&case, None).unwrap();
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
        (
            b"{}".to_vec(),
            "document",
            sealedlines_protocol::Error::Format,
        ),
        (initial, "slot", sealedlines_protocol::Error::Format),
        (other, "state", sealedlines_protocol::Error::RequestMismatch),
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
    vault.save_viewer(&case, None).unwrap();
    let ((), events) = capture(|| vault.delete_case_with(&id, true).unwrap());
    assert_clean(&events);
    assert_eq!(events.len(), 1);
    assert_eq!(events[0]["event_name"], "case.delete");
    assert_eq!(events[0]["level"], "INFO");
    assert_eq!(events[0]["rows"], 1);
    // La confirmación es una regla del caso de uso: el almacén ya no la ve.
    assert!(events[0].get("confirmed").is_none());
    // Repetirlo no borra nada y no lo anuncia.
    let ((), events) = capture(|| vault.delete_case_with(&id, true).unwrap());
    assert_clean(&events);
    assert_eq!(events.len(), 1);
    assert_eq!(events[0]["event_name"], "case.not_found");
    assert_eq!(events[0]["level"], "WARN");
    assert_eq!(events[0]["step"], "delete");
    assert!(!events[0].to_string().contains(&id));
}

/// La salida reservada ya no es la que el caso emitiría: defecto de integridad.
fn assert_tampered_outbox_logged(vault: &mut Vault, root: &Path, id: &str) {
    use crate::tests::compose::retry_export;
    use sealedlines_app::Output;
    vault
        .connection
        .execute("UPDATE outbox SET bytes=x'7b7d'", [])
        .unwrap();
    let copy = root.join("copy.slines");
    let (result, events) =
        capture(|| retry_export(vault, id, "initial", Some(Output::File(&copy))));
    assert_eq!(
        result,
        Err(sealedlines_app::AppError::Protocol(
            sealedlines_protocol::Error::Profile
        ))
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
        assert!(!event.to_string().contains(id));
    }
}

#[test]
fn log_export_unmarked_and_tampered_outbox() {
    let _serial = TEST_LOCK.lock();
    use crate::tests::compose::commit_initial;
    use sealedlines_app::{ExportResult, Output};
    let temp = private_temp();
    let mut vault = Vault::create(
        &temp.path().join("source.db"),
        Mode::Source,
        phrase(),
        phrase(),
    )
    .unwrap();
    let draft = synthetic_source();
    let preview = draft.preview_initial_now(&[2]).unwrap();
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
    assert_tampered_outbox_logged(&mut vault, temp.path(), &id);
}
