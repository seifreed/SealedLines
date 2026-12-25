//! Cortes del proceso a mitad de una escritura, con el almacén en disco.
use super::*;

const CUT_MARKER: &str = "MARCADOR_FICTICIO_DE_CORTE_7842";
/// Línea con la que el proceso hijo anuncia que llegó al punto de corte.
const CUT_READY: &str = "SEALEDLINES_PUNTO_DE_CORTE";

/// Proceso hijo: deja una transacción a medias o confirmada y espera a que lo maten.
fn hold_transaction_until_killed(directory: &Path) -> ! {
    use std::io::Write as _;
    let mut vault = SourceVault::unlock(&directory.join("cut.db"), phrase()).unwrap();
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
    // El padre espera esta línea; se escribe sin pasar por la captura del harness.
    let mut output = std::io::stdout().lock();
    writeln!(output, "{CUT_READY}").unwrap();
    output.flush().unwrap();
    drop(output);
    loop {
        std::thread::park();
    }
}

/// Lanza de nuevo `test`, y solo ella, en otro proceso que hará de hijo.
fn spawn_cut_child(directory: &Path, test: &str, phase: &str) -> std::process::Child {
    std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", test, "--nocapture"])
        .env("SEALEDLINES_CRASH_TEST", directory)
        .env("SEALEDLINES_CRASH_PHASE", phase)
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap()
}

/// Plazo para que el hijo llegue al punto de corte: abrir el almacén y
/// escribir una transacción. Holgado para una máquina cargada; sin él, un
/// hijo que se quedara parado antes de anunciarlo colgaría la prueba.
const CUT_POINT_DEADLINE: std::time::Duration = std::time::Duration::from_secs(300);

/// Espera, leyendo la salida del hijo, a que anuncie el punto de corte. Si
/// el hijo termina antes (su salida se cierra) o no lo anuncia dentro del
/// plazo, se le mata y la prueba falla.
fn wait_for_cut_point(child: &mut std::process::Child) {
    use std::io::BufRead as _;
    let output = std::io::BufReader::new(child.stdout.take().unwrap());
    let (announce, announced) = std::sync::mpsc::channel();
    // El hilo acaba cuando el hijo cierra su salida: como tarde, al matarlo.
    std::thread::spawn(move || {
        let reached = output
            .lines()
            .map_while(Result::ok)
            .any(|line| line.contains(CUT_READY));
        let _ = announce.send(reached);
    });
    let reached = announced.recv_timeout(CUT_POINT_DEADLINE);
    if reached != Ok(true) {
        let _ = child.kill();
        let _ = child.wait();
        panic!("El proceso de ensayo no llegó al punto de corte: {reached:?}");
    }
}

/// En el proceso hijo de una prueba de corte: no vuelve.
fn hold_if_cut_child() {
    if let Ok(directory) = std::env::var("SEALEDLINES_CRASH_TEST") {
        hold_transaction_until_killed(Path::new(&directory));
    }
}

/// Almacén cerrado con la tabla en la que el hijo escribe el marcador.
fn probe_store() -> (tempfile::TempDir, std::path::PathBuf) {
    let temp = private_temp();
    let path = temp.path().join("cut.db");
    let vault = SourceVault::create(&path, phrase()).unwrap();
    vault
        .connection
        .execute_batch("CREATE TABLE crash_probe(value BLOB NOT NULL)")
        .unwrap();
    vault.lock();
    (temp, path)
}

/// Corta el proceso hijo de `test` en la fase pedida, tras comprobar que el
/// marcador no está en claro en ningún archivo. Devuelve si había un diario
/// de transacción en el momento del corte.
fn cut_process(directory: &Path, test: &str, phase: &str) -> bool {
    let mut child = spawn_cut_child(directory, test, phase);
    wait_for_cut_point(&mut child);
    let found_journal = assert_marker_never_on_disk(directory);
    child.kill().unwrap();
    child.wait().unwrap();
    found_journal
}

/// Tras el corte el almacén se abre, está íntegro y tiene las filas esperadas.
fn assert_reopens_intact_with(path: &Path, expected: i64) {
    let vault = SourceVault::unlock(path, phrase()).unwrap();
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

fn probe_rows<M: Side>(vault: &Vault<M>) -> i64 {
    vault
        .connection
        .query_row("SELECT count(*) FROM crash_probe", [], |row| {
            row.get::<_, i64>(0)
        })
        .unwrap()
}

/// V19: antes del compromiso no hay salida, y lo que el corte deja en disco
/// está cifrado.
#[test]
fn v19_process_cut_before_commit_leaves_an_encrypted_journal_and_no_row() {
    hold_if_cut_child();
    let _serial = TEST_LOCK.lock();
    let (temp, path) = probe_store();
    let found_journal = cut_process(
        temp.path(),
        "vault::tests::process_cut::v19_process_cut_before_commit_leaves_an_encrypted_journal_and_no_row",
        "before",
    );
    assert!(found_journal);
    assert_reopens_intact_with(&path, 0);
}

/// V19: después del compromiso lo escrito se conserva.
#[test]
fn v19_process_cut_after_commit_keeps_the_row_and_no_plaintext() {
    hold_if_cut_child();
    let _serial = TEST_LOCK.lock();
    let (temp, path) = probe_store();
    cut_process(
        temp.path(),
        "vault::tests::process_cut::v19_process_cut_after_commit_keeps_the_row_and_no_plaintext",
        "after",
    );
    assert_reopens_intact_with(&path, 1);
}

/// V21: una base llena rechaza la escritura y, al reabrir, conserva lo confirmado.
#[test]
fn v21_full_database_refuses_the_write_and_keeps_the_committed_row() {
    let _serial = TEST_LOCK.lock();
    let (_temp, path) = probe_store();
    let path = path.as_path();
    let mut vault = SourceVault::unlock(path, phrase()).unwrap();
    vault
        .connection
        .execute(
            "INSERT INTO crash_probe VALUES(?1)",
            [CUT_MARKER.repeat(40000)],
        )
        .unwrap();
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
    let vault = SourceVault::unlock(path, phrase()).unwrap();
    assert_eq!(probe_rows(&vault), 1);
}
