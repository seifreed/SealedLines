//! Guardar y recuperar expedientes: reapertura, escrituras obsoletas y fallidas.
use super::*;

fn persistence_case() -> SourceCase {
    issue_v1(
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
    let mut source_vault = Vault::create(&source_path, Mode::Source, phrase()).unwrap();
    let mut viewer_vault = Vault::create(&viewer_path, Mode::Viewer, phrase()).unwrap();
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
