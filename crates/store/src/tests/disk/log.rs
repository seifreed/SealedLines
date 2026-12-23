//! Registro de exportaciones y lecturas rechazadas.
use super::*;

/// Emisión cancelada: no ha ocurrido nada y nada se registra.
fn assert_cancelled_commit_logged(vault: &mut Vault) {
    let draft = source();
    let preview = draft.preview_initial_now(&[3]).unwrap();
    let (result, events) = capture(|| commit_initial(vault, draft, preview, None, false).unwrap());
    assert_eq!(result, ExportResult::Cancelled);
    assert!(events.is_empty(), "{events:?}");
}

/// Emisión escrita: la reserva y un único evento de la aplicación, con el
/// tamaño del archivo.
fn assert_written_commit_logged(vault: &mut Vault, path: &Path) -> String {
    let draft = source();
    let preview = draft.preview_initial_now(&[3]).unwrap();
    let (result, events) =
        capture(|| commit_initial(vault, draft, preview, Some(Output::File(path)), false).unwrap());
    let ExportResult::Written { receipt_id: id, .. } = result else {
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
    id
}

/// El destino existe: no se sustituye y la salida queda pendiente.
fn assert_overwrite_refusal_logged(vault: &mut Vault, id: &str, path: &Path) {
    let (result, events) =
        capture(|| retry_export(vault, id, "initial", Some(Output::File(path))).unwrap());
    assert!(matches!(result, ExportResult::Pending { .. }));
    assert_clean(&events);
    let refused = named(&events, "file.overwrite_refused");
    assert_eq!(refused.len(), 1);
    assert_eq!(refused[0]["level"], "WARN");
    assert_eq!(refused[0]["step"], "persist");
    assert_eq!(refused[0]["error_type"], "AlreadyExists");
    assert!(named(&events, "delivery.pending").is_empty());
    assert!(events.iter().all(|e| e["level"] != "ERROR"));
}

/// La carpeta de destino no existe: pendiente, con el paso y el tipo de error.
fn assert_missing_folder_logged(vault: &mut Vault, id: &str, absent: &Path) {
    let (result, events) =
        capture(|| retry_export(vault, id, "initial", Some(Output::File(absent))).unwrap());
    assert!(matches!(result, ExportResult::Pending { .. }));
    assert_clean(&events);
    let pending = named(&events, "delivery.pending");
    assert_eq!(pending.len(), 1);
    assert_eq!(pending[0]["level"], "WARN");
    assert_eq!(pending[0]["step"], "tempfile");
    assert_eq!(pending[0]["error_type"], "NotFound");
    assert!(named(&events, "file.overwrite_refused").is_empty());
}

/// Operación inexistente: un aviso del almacén y ningún resultado.
fn assert_unknown_operation_logged(vault: &mut Vault, id: &str, absent: &Path) {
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

#[test]
fn log_export_results_overwrite_refused_and_pending_carry_step_and_kind() {
    let _serial = crate::test_support::TEST_LOCK.lock();
    let directory = directory();
    let mut vault =
        Vault::create(&directory.path().join("source.db"), Mode::Source, phrase()).unwrap();
    assert_cancelled_commit_logged(&mut vault);
    let path = directory.path().join("initial.slines");
    let id = assert_written_commit_logged(&mut vault, &path);
    assert_overwrite_refusal_logged(&mut vault, &id, &path);
    let absent = directory.path().join("absent").join("initial.slines");
    assert_missing_folder_logged(&mut vault, &id, &absent);
    assert_unknown_operation_logged(&mut vault, &id, &absent);
}

#[test]
fn log_read_rejections_carry_reason_kind_and_limit() {
    let _serial = crate::test_support::TEST_LOCK.lock();
    let directory = directory();
    let path = directory.path().join("conversation.TXT");
    std::fs::write(
        &path,
        include_bytes!("../../../../../examples/whatsapp/ios.txt"),
    )
    .unwrap();
    let ((), events) = capture(|| {
        read_transcript(&path).unwrap();
    });
    let read: Vec<_> = named(&events, "file.read");
    assert_eq!(read.len(), 1);
    assert_eq!(read[0]["level"], "DEBUG");
    assert_eq!(read[0]["bytes"], std::fs::metadata(&path).unwrap().len());

    let ((), events) = capture(|| {
        assert!(read_exchange(directory.path()).is_err());
        assert!(read_bounded(&path, 3).is_err());
        assert!(read_exchange(&directory.path().join("ausente.slines")).is_err());
        assert!(read_transcript(&directory.path().join("conversation.zip")).is_err());
    });
    assert_clean(&events);
    let rejected = named(&events, "file.read_rejected");
    assert_eq!(rejected.len(), 4);
    assert_eq!(events.len(), 4);
    assert!(rejected.iter().all(|e| e["level"] == "WARN"));
    // Windows no deja abrir un directorio: el rechazo llega un paso antes.
    let directory_reason = if cfg!(windows) { "open" } else { "not_regular" };
    assert_eq!(rejected[0]["reason"], directory_reason);
    assert_eq!(rejected[0]["limit"], sealedlines_protocol::DELIVERY_LIMIT);
    assert_eq!(rejected[0]["error_code"], "APP_INPUT");
    assert_eq!(rejected[1]["reason"], "limit");
    assert_eq!(rejected[1]["limit"], 3);
    assert_eq!(rejected[1]["error_code"], "PROTO_LIMIT");
    assert_eq!(rejected[2]["reason"], "open");
    assert_eq!(rejected[2]["error_type"], "NotFound");
    assert_eq!(rejected[3]["reason"], "extension");
}
