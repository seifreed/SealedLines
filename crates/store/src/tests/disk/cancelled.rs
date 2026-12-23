//! Peticiones denegadas o canceladas, con archivos y dos almacenes reales.
use super::*;
use sealedlines_app::OperationId;

/// Entrega emitida y recibida, con la petición de la posición 1 escrita en
/// `request.slines`: dos archivos de intercambio en la carpeta.
struct Requested {
    directory: tempfile::TempDir,
    origin: Vault,
    viewer: Vault,
    id: String,
    operation_id: OperationId,
    request_path: PathBuf,
}

fn requested() -> Requested {
    let directory = directory();
    let mut origin =
        Vault::create(&directory.path().join("source.db"), Mode::Source, phrase()).unwrap();
    let mut viewer =
        Vault::create(&directory.path().join("viewer.db"), Mode::Viewer, phrase()).unwrap();
    let draft = source();
    let preview = draft.preview_initial_now(&[3]).unwrap();
    let initial = directory.path().join("initial.slines");
    commit_initial(
        &mut origin,
        draft,
        preview,
        Some(Output::File(&initial)),
        false,
    )
    .unwrap();
    let id = accept_initial(&mut viewer, &read_exchange(&initial).unwrap()).unwrap();
    let request_path = directory.path().join("request.slines");
    let result = make_request(&mut viewer, &id, 1, Some(Output::File(&request_path))).unwrap();
    let ExportResult::Written { operation_id, .. } = result else {
        panic!("Petición escrita");
    };
    Requested {
        directory,
        origin,
        viewer,
        id,
        operation_id,
        request_path,
    }
}

/// Vista previa, en origen, de la petición escrita.
fn request_preview(requested: &Requested) -> sealedlines_protocol::SourcePreview {
    requested
        .origin
        .load_source(&requested.id)
        .unwrap()
        .preview_request_now(&read_exchange(&requested.request_path).unwrap())
        .unwrap()
}

/// V14: cero archivos de respuesta.
#[test]
fn v14_denied_request_writes_no_answer_file() {
    let _serial = crate::test_support::TEST_LOCK.lock();
    let requested = requested();
    let preview = request_preview(&requested);
    let Requested {
        directory,
        mut origin,
        id,
        ..
    } = requested;
    assert_eq!(
        decide_request(&mut origin, &id, preview, Decision::Deny, None).unwrap(),
        ExportResult::Denied
    );
    assert_eq!(
        std::fs::read_dir(directory.path())
            .unwrap()
            .filter_map(Result::ok)
            .filter(|e| e.path().extension().is_some_and(|e| e == "slines"))
            .count(),
        2
    );
}

/// V15: una petición cancelada no vuelve a salir.
#[test]
fn v15_cancelled_request_is_not_exported_again() {
    let _serial = crate::test_support::TEST_LOCK.lock();
    let requested = requested();
    let preview = request_preview(&requested);
    let Requested {
        directory,
        mut origin,
        mut viewer,
        id,
        operation_id,
        ..
    } = requested;
    decide_request(&mut origin, &id, preview, Decision::Deny, None).unwrap();
    let mut case = viewer.load_viewer(&id).unwrap();
    case.cancel_request(1).unwrap();
    viewer.save_viewer(&case, None).unwrap();
    let copy = directory.path().join("copy.slines");
    assert!(retry_export(&mut viewer, &id, &operation_id, Some(Output::File(&copy))).is_err());
    assert!(!copy.exists());
    assert_eq!(
        std::fs::read_dir(directory.path())
            .unwrap()
            .filter_map(Result::ok)
            .filter(|e| e.path().extension().is_some_and(|e| e == "slines"))
            .count(),
        2
    );
}
