//! Cortes y reinicios del proceso con el almacén en disco.
use super::*;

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
            "vault::tests::process::v19_v21_process_cut_encrypted_journal_and_full_database",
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
    let vault = Vault::create(&path, Mode::Source, phrase()).unwrap();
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
    let id = viewer_vault.list_cases(0).unwrap().remove(0).id;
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
        "../../../../../examples/whatsapp/android.txt"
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
            "vault::tests::process::v05_process_restart",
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
    let mut source_vault =
        Vault::create(&temp.path().join("source.db"), Mode::Source, phrase()).unwrap();
    let mut viewer_vault =
        Vault::create(&temp.path().join("viewer.db"), Mode::Viewer, phrase()).unwrap();
    let rows = imported_rows();
    let mut source = issue_v1(rows, "Destinatario ficticio".into()).unwrap();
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
