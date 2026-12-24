//! Registro de las exportaciones: canceladas, escritas, rechazadas y pendientes.
use super::*;

/// Carpeta privada con el almacén de la fuente recién creado.
fn source_vault() -> (tempfile::TempDir, SourceVault) {
    let directory = directory();
    let vault = SourceVault::create(&directory.path().join("source.db"), phrase()).unwrap();
    (directory, vault)
}

/// Emite la entrega inicial en `path`, fuera de toda captura. Devuelve el recibo.
fn delivered(vault: &mut SourceVault, path: &Path) -> String {
    let draft = source();
    let preview = draft.preview_initial_now(&[3]).unwrap();
    let result = commit_initial(vault, draft, preview, Some(Output::File(path)), false).unwrap();
    let ExportResult::Written { receipt_id: id, .. } = result else {
        panic!("Se debe crear la entrega");
    };
    id
}

/// Emisión cancelada: no ha ocurrido nada y nada se registra.
#[test]
fn log_cancelled_initial_is_silent() {
    let _serial = crate::test_support::TEST_LOCK.lock();
    let (_directory, mut vault) = source_vault();
    let vault = &mut vault;
    let draft = source();
    let preview = draft.preview_initial_now(&[3]).unwrap();
    let (result, events) = capture(|| commit_initial(vault, draft, preview, None, false).unwrap());
    assert_eq!(result, ExportResult::Cancelled);
    assert!(events.is_empty(), "{events:?}");
}

/// Emisión escrita: la reserva y un único evento de la aplicación, con el
/// tamaño del archivo.
#[test]
fn log_written_initial_is_the_reserve_and_one_app_event_with_the_file_size() {
    let _serial = crate::test_support::TEST_LOCK.lock();
    let (directory, mut vault) = source_vault();
    let vault = &mut vault;
    let path = directory.path().join("initial.slines");
    let path = path.as_path();
    let draft = source();
    let preview = draft.preview_initial_now(&[3]).unwrap();
    let (result, events) =
        capture(|| commit_initial(vault, draft, preview, Some(Output::File(path)), false).unwrap());
    let ExportResult::Written { .. } = result else {
        panic!("Se debe crear la entrega");
    };
    assert_clean(&events);
    assert!(
        events
            .iter()
            .all(|e| e["level"] != "WARN" && e["level"] != "ERROR")
    );
    let size = std::fs::metadata(path).unwrap().len();
    let reserved = named(&events, "outbox.reserve");
    assert_eq!(reserved[0]["kind"], "initial");
    assert_eq!(reserved[0]["bytes"], size);
    let written = named(&events, "delivery.written");
    assert_eq!(written.len(), 1);
    assert_eq!(written[0]["level"], "INFO");
    assert_eq!(written[0]["bytes"], size);
    let from_app: Vec<_> = events.iter().filter(|e| e["component"] == "app").collect();
    assert_eq!(from_app.len(), 1, "{from_app:?}");
}

/// El destino existe: no se sustituye y la salida queda pendiente.
#[test]
fn log_retry_onto_an_existing_file_is_one_overwrite_refusal_warning() {
    let _serial = crate::test_support::TEST_LOCK.lock();
    let (directory, mut vault) = source_vault();
    let vault = &mut vault;
    let path = directory.path().join("initial.slines");
    let path = path.as_path();
    let id = delivered(vault, path);
    let id = id.as_str();
    let (result, events) =
        capture(|| retry_export(vault, id, "initial", Some(Output::File(path))).unwrap());
    assert!(matches!(result, ExportResult::Pending { .. }));
    assert_clean(&events);
    let refused = named(&events, "file.overwrite_refused");
    assert_eq!(refused.len(), 1);
    assert_eq!(refused[0]["level"], "WARN");
    assert_eq!(refused[0]["step"], "publish");
    assert_eq!(refused[0]["error_type"], "AlreadyExists");
    assert!(named(&events, "delivery.pending").is_empty());
    assert!(events.iter().all(|e| e["level"] != "ERROR"));
}

/// La carpeta de destino no existe: pendiente, con el paso y el tipo de error.
#[test]
fn log_retry_into_a_missing_folder_is_one_pending_warning_with_step_and_kind() {
    let _serial = crate::test_support::TEST_LOCK.lock();
    let (directory, mut vault) = source_vault();
    let vault = &mut vault;
    let id = delivered(vault, &directory.path().join("initial.slines"));
    let id = id.as_str();
    let absent = directory.path().join("absent").join("initial.slines");
    let absent = absent.as_path();
    let (result, events) =
        capture(|| retry_export(vault, id, "initial", Some(Output::File(absent))).unwrap());
    assert!(matches!(result, ExportResult::Pending { .. }));
    assert_clean(&events);
    let pending = named(&events, "delivery.pending");
    assert_eq!(pending.len(), 1);
    assert_eq!(pending[0]["level"], "WARN");
    assert_eq!(pending[0]["step"], "prepare");
    assert_eq!(pending[0]["error_type"], "NotFound");
    assert!(named(&events, "file.overwrite_refused").is_empty());
}

/// Operación inexistente: un aviso del almacén y ningún resultado.
#[test]
fn log_retry_of_an_unknown_operation_is_one_outbox_warning_without_the_receipt() {
    let _serial = crate::test_support::TEST_LOCK.lock();
    let (directory, mut vault) = source_vault();
    let vault = &mut vault;
    let id = delivered(vault, &directory.path().join("initial.slines"));
    let id = id.as_str();
    let absent = directory.path().join("absent").join("initial.slines");
    let absent = absent.as_path();
    let (result, events) =
        capture(|| retry_export(vault, id, "desconocida", Some(Output::File(absent))));
    assert_eq!(result, Err(AppError::Vault(VaultError::Open)));
    assert_clean(&events);
    assert_eq!(events.len(), 1);
    assert_eq!(events[0]["event_name"], "outbox.not_found");
    assert_eq!(events[0]["level"], "WARN");
    for event in &events {
        assert!(!event.to_string().contains(id));
    }
}
