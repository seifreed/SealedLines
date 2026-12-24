//! Reinicio del proceso: otro proceso continúa el expediente guardado.
use super::*;
use sealedlines_protocol::test_support::TestEntropy;

/// Proceso reiniciado: continúa el caso guardado con una ampliación.
fn continue_case_after_restart(directory: &Path) {
    let mut source_vault = SourceVault::unlock(&directory.join("source.db"), phrase()).unwrap();
    let mut viewer_vault = ViewerVault::unlock(&directory.join("viewer.db"), phrase()).unwrap();
    let id = viewer_vault.list_cases(0).unwrap().remove(0).id;
    let mut source = source_vault.load_source(&id).unwrap();
    let mut viewer = viewer_vault.load_viewer(&id).unwrap();
    let request = viewer.make_request(2, &mut TestEntropy).unwrap();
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
    session
        .accept(&review, sealedlines_protocol::test_support::ALL_CONFIRMED)
        .unwrap()
}

fn rerun_restart_test_in_new_process(directory: &Path) -> std::process::Output {
    std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "vault::tests::process_restart::v05_case_saved_before_a_restart_continues_in_a_new_process",
            "--nocapture",
        ])
        .env("SEALEDLINES_TEST_RESTART_DIR", directory)
        .output()
        .unwrap()
}

#[test]
fn v05_case_saved_before_a_restart_continues_in_a_new_process() {
    let _serial = TEST_LOCK.lock();
    use sealedlines_protocol::{VisibleLine, verify_initial};
    if let Some(directory) = std::env::var_os("SEALEDLINES_TEST_RESTART_DIR") {
        continue_case_after_restart(&std::path::PathBuf::from(directory));
        return;
    }
    let temp = private_temp();
    let mut source_vault = SourceVault::create(&temp.path().join("source.db"), phrase()).unwrap();
    let mut viewer_vault = ViewerVault::create(&temp.path().join("viewer.db"), phrase()).unwrap();
    let rows = imported_rows();
    let mut source = issue_v1(rows, "Destinatario ficticio".into()).unwrap();
    let initial = source
        .decide_now(source.preview_initial_now(&[3]).unwrap(), APPROVE)
        .unwrap()
        .unwrap();
    source_vault.save_source(&source, None).unwrap();
    let mut viewer = ViewerCase::open(verify_initial(&initial).unwrap());
    let id = viewer.receipt_id().to_owned();
    viewer_vault.save_viewer(&viewer, None).unwrap();
    viewer.make_request(2, &mut TestEntropy).unwrap();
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
    let viewer_vault = ViewerVault::unlock(&temp.path().join("viewer.db"), phrase()).unwrap();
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
