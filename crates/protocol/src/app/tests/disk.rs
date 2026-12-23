use crate::app::{AppError, ExportResult, Output, VaultError};
use crate::{
    Error, ImportResult, SourceCase,
    store::{
        test_support::{
            accept_grant, accept_initial, commit_initial, decide_request, make_request,
            read_bounded, read_exchange, read_transcript, retry_export,
        },
        vault::{Mode, Vault},
    },
    test_support::SystemTimed as _,
    transcript::{ImportError, ImportSession},
};
use std::path::Path;
use zeroize::Zeroizing;
fn phrase() -> Zeroizing<String> {
    Zeroizing::new("frase exclusiva del ensayo de archivos".into())
}
fn directory() -> tempfile::TempDir {
    let directory = tempfile::tempdir().unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(directory.path(), std::fs::Permissions::from_mode(0o700)).unwrap();
    }
    directory
}
fn source() -> SourceCase {
    let mut session = ImportSession::parse(include_bytes!(
        "../../../../../examples/whatsapp/android.txt"
    ))
    .unwrap();
    let review = session.review_range(2, 4).unwrap();
    SourceCase::new(
        session.accept(review, true, true, true).unwrap(),
        "Destino ficticio".into(),
    )
    .unwrap()
}
#[test]
fn v05_v19_v20_real_files_two_vaults_retry_and_cancel() {
    let _serial = crate::test_support::TEST_LOCK.lock();
    let directory = directory();
    let source_path = directory.path().join("source.db");
    let viewer_path = directory.path().join("viewer.db");
    let mut source_vault = Vault::create(&source_path, Mode::Source, phrase(), phrase()).unwrap();
    let mut viewer_vault = Vault::create(&viewer_path, Mode::Viewer, phrase(), phrase()).unwrap();
    let draft = source();
    let preview = draft.preview_initial(&[3]).unwrap();
    assert_eq!(
        commit_initial(&mut source_vault, draft, preview, None, false).unwrap(),
        ExportResult::Cancelled
    );
    assert!(source_vault.list_cases(0).unwrap().is_empty());
    let draft = source();
    let preview = draft.preview_initial(&[3]).unwrap();
    let initial_path = directory.path().join("initial.slines");
    let result = commit_initial(
        &mut source_vault,
        draft,
        preview,
        Some(Output::File(&initial_path)),
        false,
    )
    .unwrap();
    let ExportResult::Written { receipt_id: id, .. } = result else {
        panic!("Se debe crear la entrega");
    };
    let duplicate = source();
    let preview = duplicate.preview_initial(&[3]).unwrap();
    let forbidden = directory.path().join("duplicate.slines");
    assert_eq!(
        commit_initial(
            &mut source_vault,
            duplicate,
            preview,
            Some(Output::File(&forbidden)),
            false
        ),
        Err(AppError::Vault(VaultError::Write))
    );
    assert!(!forbidden.exists());
    assert_eq!(source_vault.list_cases(0).unwrap().len(), 1);
    let original = std::fs::read(&initial_path).unwrap();
    assert!(matches!(
        retry_export(
            &mut source_vault,
            &id,
            "initial",
            Some(Output::File(&initial_path))
        )
        .unwrap(),
        ExportResult::Pending { .. }
    ));
    assert_eq!(std::fs::read(&initial_path).unwrap(), original);
    accept_initial(&mut viewer_vault, &read_exchange(&initial_path).unwrap()).unwrap();
    let request_path = directory.path().join("request.slines");
    assert!(matches!(
        make_request(&mut viewer_vault, &id, 2, Some(Output::File(&request_path))).unwrap(),
        ExportResult::Written { .. }
    ));
    source_vault.lock();
    viewer_vault.lock();
    let mut source_vault = Vault::unlock(&source_path, Mode::Source, phrase()).unwrap();
    let mut viewer_vault = Vault::unlock(&viewer_path, Mode::Viewer, phrase()).unwrap();
    let request = read_exchange(&request_path).unwrap();
    let case = source_vault.load_source(&id).unwrap();
    let preview = case.preview_request(&request).unwrap();
    let absent = directory.path().join("absent").join("grant.slines");
    let result = decide_request(
        &mut source_vault,
        &id,
        preview,
        true,
        Some(Output::File(&absent)),
        false,
    )
    .unwrap();
    let ExportResult::Pending { operation_id, .. } = result else {
        panic!("Salida recuperable");
    };
    let grant_path = directory.path().join("grant.slines");
    assert!(matches!(
        retry_export(
            &mut source_vault,
            &id,
            &operation_id,
            Some(Output::File(&grant_path))
        )
        .unwrap(),
        ExportResult::Written { .. }
    ));
    let grant = read_exchange(&grant_path).unwrap();
    assert_eq!(
        accept_grant(&mut viewer_vault, &id, &grant).unwrap(),
        ImportResult::Applied
    );
    assert_eq!(
        accept_grant(&mut viewer_vault, &id, &grant).unwrap(),
        ImportResult::AlreadyApplied
    );
    assert!(matches!(
        viewer_vault.load_viewer(&id).unwrap().visible_lines()[0],
        crate::VisibleLine::Private { position: 1 }
    ));
    let second_path = directory.path().join("grant-copy.slines");
    retry_export(
        &mut source_vault,
        &id,
        &operation_id,
        Some(Output::File(&second_path)),
    )
    .unwrap();
    assert_eq!(read_exchange(&second_path).unwrap(), grant);
}
#[test]
fn v2_real_files_two_vaults_keep_the_padding_across_restarts() {
    let _serial = crate::test_support::TEST_LOCK.lock();
    let directory = directory();
    let source_path = directory.path().join("source.db");
    let viewer_path = directory.path().join("viewer.db");
    let mut source_vault = Vault::create(&source_path, Mode::Source, phrase(), phrase()).unwrap();
    let mut viewer_vault = Vault::create(&viewer_path, Mode::Viewer, phrase(), phrase()).unwrap();
    let mut session = ImportSession::parse(include_bytes!(
        "../../../../../examples/whatsapp/android.txt"
    ))
    .unwrap();
    let review = session.review_range(2, 4).unwrap();
    let draft = SourceCase::new_v2(
        session.accept(review, true, true, true).unwrap(),
        "Destino ficticio".into(),
    )
    .unwrap();
    let first = draft.first_position();
    let filler = if first > 1 { 1 } else { 16 };
    let preview = draft.preview_initial(&[first + 2]).unwrap();
    let initial_path = directory.path().join("initial.slines");
    let result = commit_initial(
        &mut source_vault,
        draft,
        preview,
        Some(Output::File(&initial_path)),
        false,
    )
    .unwrap();
    let ExportResult::Written { receipt_id: id, .. } = result else {
        panic!("Se debe crear la entrega");
    };
    accept_initial(&mut viewer_vault, &read_exchange(&initial_path).unwrap()).unwrap();
    let request_path = directory.path().join("request.slines");
    let filler_path = directory.path().join("filler.slines");
    for (position, path) in [(first + 1, &request_path), (filler, &filler_path)] {
        assert!(matches!(
            make_request(&mut viewer_vault, &id, position, Some(Output::File(path))).unwrap(),
            ExportResult::Written { .. }
        ));
    }
    source_vault.lock();
    viewer_vault.lock();
    let mut source_vault = Vault::unlock(&source_path, Mode::Source, phrase()).unwrap();
    let mut viewer_vault = Vault::unlock(&viewer_path, Mode::Viewer, phrase()).unwrap();
    let case = source_vault.load_source(&id).unwrap();
    assert_eq!(case.format_version(), 2);
    assert_eq!(case.first_position(), first);
    assert_eq!(case.receipt_positions(), 16);
    // El relleno pedido se descarta sin archivo; el mensaje real se concede.
    assert!(matches!(
        case.preview_request(&read_exchange(&filler_path).unwrap()),
        Err(Error::Filler)
    ));
    let preview = case
        .preview_request(&read_exchange(&request_path).unwrap())
        .unwrap();
    let grant_path = directory.path().join("grant.slines");
    assert!(matches!(
        decide_request(
            &mut source_vault,
            &id,
            preview,
            true,
            Some(Output::File(&grant_path)),
            false
        )
        .unwrap(),
        ExportResult::Written { .. }
    ));
    assert_eq!(
        accept_grant(&mut viewer_vault, &id, &read_exchange(&grant_path).unwrap()).unwrap(),
        ImportResult::Applied
    );
    let viewer = viewer_vault.load_viewer(&id).unwrap();
    assert_eq!(viewer.format_version(), 2);
    let lines = viewer.visible_lines();
    assert_eq!(lines.len(), 16);
    let shown: Vec<_> = lines
        .iter()
        .filter_map(|line| match line {
            crate::VisibleLine::Revealed { position, .. } => Some(*position),
            crate::VisibleLine::Private { .. } => None,
        })
        .collect();
    assert_eq!(shown, [first + 1, first + 2]);
}
#[test]
fn v14_v15_cancelled_request_cannot_be_reexported_or_answered() {
    let _serial = crate::test_support::TEST_LOCK.lock();
    let directory = directory();
    let mut origin = Vault::create(
        &directory.path().join("source.db"),
        Mode::Source,
        phrase(),
        phrase(),
    )
    .unwrap();
    let mut viewer = Vault::create(
        &directory.path().join("viewer.db"),
        Mode::Viewer,
        phrase(),
        phrase(),
    )
    .unwrap();
    let draft = source();
    let preview = draft.preview_initial(&[3]).unwrap();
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
    let preview = origin
        .load_source(&id)
        .unwrap()
        .preview_request(&read_exchange(&request_path).unwrap())
        .unwrap();
    assert_eq!(
        decide_request(&mut origin, &id, preview, false, None, false).unwrap(),
        ExportResult::Denied
    );
    let mut case = viewer.load_viewer(&id).unwrap();
    case.cancel_request(1).unwrap();
    viewer.save_viewer(&case).unwrap();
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

#[test]
fn imp_input_single_descriptor_regular_files_and_limits() {
    let _serial = crate::test_support::TEST_LOCK.lock();
    let directory = directory();
    let path = directory.path().join("conversation.TXT");
    let original = include_bytes!("../../../../../examples/whatsapp/ios.txt");
    std::fs::write(&path, original).unwrap();
    let mut session = read_transcript(&path).unwrap();
    assert_eq!(session.review_range(2, 4).unwrap().rows().len(), 3);
    assert_eq!(std::fs::read(&path).unwrap(), original);
    assert!(matches!(
        read_exchange(directory.path()),
        Err(AppError::Input)
    ));
    assert_eq!(
        read_bounded(&path, 3),
        Err(AppError::Protocol(Error::Limit))
    );
    let zip = directory.path().join("conversation.zip");
    std::fs::write(&zip, original).unwrap();
    assert!(matches!(
        read_transcript(&zip),
        Err(AppError::Import(ImportError::Input))
    ));
    // La extensión decide la fuente: `.json` es un chat de Telegram.
    let json = directory.path().join("RESULT.Json");
    std::fs::write(
        &json,
        include_bytes!("../../../../../examples/telegram/result.json"),
    )
    .unwrap();
    assert_eq!(
        read_transcript(&json).unwrap().profile(),
        crate::transcript::Profile::Telegram
    );
    std::fs::write(&json, original).unwrap();
    assert!(matches!(
        read_transcript(&json),
        Err(AppError::Import(ImportError::Json))
    ));
    assert!(matches!(
        read_transcript(&directory.path().join("ausente.txt")),
        Err(AppError::Import(ImportError::Input))
    ));
    #[cfg(unix)]
    {
        let link = directory.path().join("link.TXT");
        std::os::unix::fs::symlink(&path, &link).unwrap();
        assert!(matches!(read_exchange(&link), Err(AppError::Input)));
        assert!(matches!(
            read_exchange(Path::new("/dev/null")),
            Err(AppError::Input)
        ));
    }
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

#[test]
fn log_export_results_overwrite_refused_and_pending_carry_step_and_kind() {
    let _serial = crate::test_support::TEST_LOCK.lock();
    let directory = directory();
    let mut vault = Vault::create(
        &directory.path().join("source.db"),
        Mode::Source,
        phrase(),
        phrase(),
    )
    .unwrap();
    let draft = source();
    let preview = draft.preview_initial(&[3]).unwrap();
    let (result, events) =
        capture(|| commit_initial(&mut vault, draft, preview, None, false).unwrap());
    assert_eq!(result, ExportResult::Cancelled);
    assert_clean(&events);
    assert_eq!(events.len(), 1);
    assert_eq!(events[0]["event_name"], "delivery.initial");
    assert_eq!(events[0]["result"], "cancelled");

    let draft = source();
    let preview = draft.preview_initial(&[3]).unwrap();
    let path = directory.path().join("initial.slines");
    let (result, events) = capture(|| {
        commit_initial(&mut vault, draft, preview, Some(Output::File(&path)), false).unwrap()
    });
    let ExportResult::Written { receipt_id: id, .. } = result else {
        panic!("Se debe crear la entrega");
    };
    assert_clean(&events);
    assert!(
        events
            .iter()
            .all(|e| e["level"] != "WARN" && e["level"] != "ERROR")
    );
    let size = std::fs::metadata(&path).unwrap().len();
    let reserved = named(&events, "outbox.reserve");
    assert_eq!(reserved[0]["kind"], "initial");
    assert_eq!(reserved[0]["bytes"], size);
    let written = named(&events, "delivery.written");
    assert_eq!(written.len(), 1);
    assert_eq!(written[0]["level"], "INFO");
    assert_eq!(written[0]["bytes"], size);
    let resolved = named(&events, "delivery.initial");
    assert_eq!(resolved.len(), 1);
    assert_eq!(resolved[0]["level"], "DEBUG");
    assert_eq!(resolved[0]["result"], "written");

    // El destino existe: no se sustituye y la salida queda pendiente.
    let (result, events) =
        capture(|| retry_export(&mut vault, &id, "initial", Some(Output::File(&path))).unwrap());
    assert!(matches!(result, ExportResult::Pending { .. }));
    assert_clean(&events);
    let refused = named(&events, "file.overwrite_refused");
    assert_eq!(refused.len(), 1);
    assert_eq!(refused[0]["level"], "WARN");
    assert_eq!(refused[0]["step"], "persist");
    assert_eq!(refused[0]["error_type"], "AlreadyExists");
    assert!(named(&events, "delivery.pending").is_empty());
    assert_eq!(named(&events, "delivery.retry")[0]["result"], "pending");
    assert!(events.iter().all(|e| e["level"] != "ERROR"));

    // La carpeta de destino no existe: pendiente, con el paso y el tipo de error.
    let absent = directory.path().join("absent").join("initial.slines");
    let (result, events) =
        capture(|| retry_export(&mut vault, &id, "initial", Some(Output::File(&absent))).unwrap());
    assert!(matches!(result, ExportResult::Pending { .. }));
    assert_clean(&events);
    let pending = named(&events, "delivery.pending");
    assert_eq!(pending.len(), 1);
    assert_eq!(pending[0]["level"], "WARN");
    assert_eq!(pending[0]["step"], "tempfile");
    assert_eq!(pending[0]["error_type"], "NotFound");
    assert!(named(&events, "file.overwrite_refused").is_empty());
    assert_eq!(named(&events, "delivery.retry")[0]["result"], "pending");

    // Operación inexistente: un aviso del almacén y ningún resultado.
    let (result, events) =
        capture(|| retry_export(&mut vault, &id, "desconocida", Some(Output::File(&absent))));
    assert_eq!(result, Err(AppError::Vault(VaultError::Open)));
    assert_clean(&events);
    assert_eq!(events.len(), 1);
    assert_eq!(events[0]["event_name"], "outbox.not_found");
    assert_eq!(events[0]["level"], "WARN");
    for event in &events {
        assert!(!event.to_string().contains(&id));
    }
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
    assert_eq!(rejected[0]["limit"], crate::DELIVERY_LIMIT);
    assert_eq!(rejected[0]["error_code"], "APP_INPUT");
    assert_eq!(rejected[1]["reason"], "limit");
    assert_eq!(rejected[1]["limit"], 3);
    assert_eq!(rejected[1]["error_code"], "PROTO_LIMIT");
    assert_eq!(rejected[2]["reason"], "open");
    assert_eq!(rejected[2]["error_type"], "NotFound");
    assert_eq!(rejected[3]["reason"], "extension");
}

#[test]
fn log_never_leaks_paths_phrases_text_labels_or_identifiers() {
    let _serial = crate::test_support::TEST_LOCK.lock();
    const PHRASE: &str = "FRASE_CENTINELA_de_acceso_91";
    const WRONG: &str = "OTRA_FRASE_CENTINELA_err_92";
    const FOLDER: &str = "CARPETA_CENTINELA_";
    const FILE: &str = "ARCHIVO_CENTINELA";
    const TEXT: &str = "TEXTO_CENTINELA_PRIVADO";
    const LABEL: &str = "ETIQUETA_CENTINELA";
    let secret = |text: &str| Zeroizing::new(String::from(text));
    let directory = tempfile::Builder::new().prefix(FOLDER).tempdir().unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(directory.path(), std::fs::Permissions::from_mode(0o700)).unwrap();
    }
    let file = |name: &str| directory.path().join(format!("{FILE}_{name}"));
    let draft = || {
        SourceCase::new(
            (1..=3)
                .map(|n| crate::FrozenLine {
                    // El protocolo solo admite alias de una letra.
                    alias: if n == 2 { "B" } else { "A" }.into(),
                    text: format!("{TEXT} número {n}"),
                })
                .collect(),
            LABEL.into(),
        )
        .unwrap()
    };
    let (identifiers, events) = capture_all(|| {
        let source_path = file("source.db");
        let viewer_path = file("viewer.db");
        let mut origin =
            Vault::create(&source_path, Mode::Source, secret(PHRASE), secret(PHRASE)).unwrap();
        let mut viewer =
            Vault::create(&viewer_path, Mode::Viewer, secret(PHRASE), secret(PHRASE)).unwrap();

        // Camino feliz completo entre los dos almacenes.
        let case = draft();
        let preview = case.preview_initial(&[3]).unwrap();
        let initial = file("initial.slines");
        let ExportResult::Written { receipt_id: id, .. } = commit_initial(
            &mut origin,
            case,
            preview,
            Some(Output::File(&initial)),
            false,
        )
        .unwrap() else {
            panic!("Se debe crear la entrega");
        };
        let delivery = read_exchange(&initial).unwrap();
        assert_eq!(accept_initial(&mut viewer, &delivery).unwrap(), id);
        assert_eq!(accept_initial(&mut viewer, &delivery).unwrap(), id);
        let request_path = file("request.slines");
        let ExportResult::Written {
            operation_id: request_id,
            ..
        } = make_request(&mut viewer, &id, 2, Some(Output::File(&request_path))).unwrap()
        else {
            panic!("Petición escrita");
        };
        let request = read_exchange(&request_path).unwrap();
        let preview = origin
            .load_source(&id)
            .unwrap()
            .preview_request(&request)
            .unwrap();
        let ExportResult::Pending {
            operation_id: grant_id,
            ..
        } = decide_request(
            &mut origin,
            &id,
            preview,
            true,
            Some(Output::File(&file("absent").join("grant.slines"))),
            false,
        )
        .unwrap()
        else {
            panic!("Salida recuperable");
        };
        let grant_path = file("grant.slines");
        assert!(matches!(
            retry_export(&mut origin, &id, &grant_id, Some(Output::File(&grant_path))).unwrap(),
            ExportResult::Written { .. }
        ));
        let grant = read_exchange(&grant_path).unwrap();
        assert_eq!(
            accept_grant(&mut viewer, &id, &grant).unwrap(),
            ImportResult::Applied
        );
        assert_eq!(
            accept_grant(&mut viewer, &id, &grant).unwrap(),
            ImportResult::AlreadyApplied
        );
        assert_eq!(origin.list_cases(0).unwrap(), std::slice::from_ref(&id));
        assert_eq!(origin.operations(&id).unwrap().len(), 2);

        // Caminos de fallo.
        assert!(matches!(
            retry_export(&mut origin, &id, &grant_id, Some(Output::File(&grant_path))).unwrap(),
            ExportResult::Pending { .. }
        ));
        assert!(
            retry_export(
                &mut origin,
                &id,
                "OPERACION_CENTINELA",
                Some(Output::File(&grant_path))
            )
            .is_err()
        );
        assert!(retry_export(&mut origin, &id, &grant_id, None).is_ok());
        let duplicate = draft();
        let preview = duplicate.preview_initial(&[3]).unwrap();
        assert!(
            commit_initial(
                &mut origin,
                duplicate,
                preview,
                Some(Output::File(&file("duplicate.slines"))),
                false
            )
            .is_err()
        );
        assert!(accept_grant(&mut viewer, &id, &delivery).is_err());
        assert!(accept_grant(&mut viewer, "RECIBO_CENTINELA", &grant).is_err());
        assert!(accept_initial(&mut origin, &delivery).is_err());
        assert!(make_request(&mut origin, &id, 1, Some(Output::File(&request_path))).is_err());
        assert!(origin.load_source("RECIBO_CENTINELA").is_err());
        let mut stale = viewer.load_viewer(&id).unwrap();
        let mut current = viewer.load_viewer(&id).unwrap();
        current.compare_receipt(&id).unwrap();
        viewer.save_viewer(&current).unwrap();
        stale.make_request(1).unwrap();
        assert!(viewer.save_viewer(&stale).is_err());
        assert!(read_exchange(&file("ausente.slines")).is_err());
        assert!(read_exchange(directory.path()).is_err());
        assert!(read_transcript(&file("conversation.zip")).is_err());
        std::fs::write(file("conversation.txt"), format!("{TEXT} sin formato")).unwrap();
        let _ = read_transcript(&file("conversation.txt"));
        assert!(read_bounded(&file("conversation.txt"), 3).is_err());
        assert!(
            crate::store::privacy::private_directory(&file("conversation.txt").join("sub"))
                .is_err()
        );
        assert!(origin.delete_case(&id, false).is_err());
        assert!(Vault::unlock(&source_path, Mode::Source, secret(PHRASE)).is_err());
        origin.delete_case(&id, true).unwrap();
        origin.lock();
        viewer.lock();
        assert!(Vault::unlock(&source_path, Mode::Source, secret(WRONG)).is_err());
        assert!(Vault::unlock(&source_path, Mode::Viewer, secret(PHRASE)).is_err());
        assert!(Vault::unlock(&source_path, Mode::Source, secret("corta")).is_err());
        assert!(Vault::create(&source_path, Mode::Source, secret(PHRASE), secret(PHRASE)).is_err());
        assert!(
            Vault::create(
                &file("otra.db"),
                Mode::Source,
                secret(PHRASE),
                secret(WRONG)
            )
            .is_err()
        );
        assert!(Vault::unlock(&file("ausente.db"), Mode::Source, secret(PHRASE)).is_err());
        std::fs::write(file("ajeno.db"), format!("{TEXT} que no es un almacén")).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(file("ajeno.db"), std::fs::Permissions::from_mode(0o600))
                .unwrap();
        }
        assert!(Vault::unlock(&file("ajeno.db"), Mode::Source, secret(PHRASE)).is_err());
        Vault::unlock(&viewer_path, Mode::Viewer, secret(PHRASE))
            .unwrap()
            .lock();
        vec![id, request_id, grant_id]
    });
    assert_clean(&events);
    // La prueba no es vacía: ha pasado por éxitos, avisos y errores.
    for name in [
        "vault.create",
        "vault.open",
        "vault.close",
        "vault.migrate",
        "vault.save",
        "vault.key_rejected",
        "vault.lock_contention",
        "vault.open_rejected",
        "vault.create_rejected",
        "vault.mode_mismatch",
        "vault.stale_write",
        "vault.write_failed",
        "outbox.reserve",
        "outbox.read",
        "outbox.mark_written",
        "outbox.not_found",
        "outbox.list",
        "case.load",
        "case.list",
        "case.not_found",
        "case.delete",
        "case.delete_refused",
        "file.read",
        "file.read_rejected",
        "file.overwrite_refused",
        "privacy.directory_failed",
        "delivery.pending",
        "delivery.written",
        "delivery.initial",
        "delivery.decision",
        "delivery.accept_initial",
        "delivery.accept_grant",
        "delivery.rejected",
        "delivery.retry",
        "request.make",
    ] {
        assert!(!named(&events, name).is_empty(), "falta {name}");
    }
    let all: String = events.iter().map(|e| format!("{e}\n")).collect();
    let folder = directory.path().to_string_lossy().into_owned();
    let folder_name = directory
        .path()
        .file_name()
        .unwrap()
        .to_string_lossy()
        .into_owned();
    let mut forbidden: Vec<String> = [
        PHRASE,
        WRONG,
        "corta",
        FOLDER,
        FILE,
        TEXT,
        LABEL,
        "CENTINELA",
        ".slines",
        ".db",
        ".txt",
        ".zip",
    ]
    .map(String::from)
    .to_vec();
    forbidden.push(folder);
    forbidden.push(folder_name);
    if let Some(temporary) = std::env::temp_dir().to_str() {
        forbidden.push(temporary.trim_end_matches('/').to_owned());
    }
    forbidden.extend(identifiers);
    for secret in &forbidden {
        assert!(secret.len() >= 3, "centinela demasiado corto");
        assert!(!all.contains(secret.as_str()), "fuga de {secret:?}");
    }
}
