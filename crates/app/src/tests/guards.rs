//! Rechazos de los casos de uso que no pertenecen a un flujo concreto: un
//! archivo de un expediente que el almacén no guarda, una entrada que no se
//! deja leer, una salida reservada que no es lo que debería y los nombres
//! fijos con los que todo ello consta.
use super::desk::{Desk, INITIAL};
use crate::{
    AppError, Confirmation, DuressError, Mode, OperationId, Reservation, VaultError,
    demo::{DemoError, refused_untouched},
    import::{classify, open_exchange, read_exchange},
    ports::{AnyStore, ExchangeFiles as _, ReadStep, SourceStore as _, WriteStep},
    retry::preview_retry,
    test_support::{MemoryFiles, MemoryStore, internals},
};
use sealedlines_diagnostics::testing::{capture, named};
use sealedlines_protocol::{
    DELIVERY_LIMIT, Error, Operation,
    codes::CodeError,
    transcript::{INPUT_LIMIT, ImportError},
};
use std::{error::Error as _, path::Path};

/// Un archivo de un expediente que este almacén no guarda no es un fallo del
/// almacén: falta la entrega inicial de ese recibo, y eso consta una vez.
#[test]
fn exchange_file_of_a_case_the_store_does_not_keep_is_an_unknown_receipt() {
    let desk = Desk::new();
    let mut stranger = Desk::new();
    let (_, request) = stranger.ask(1, "/intercambio/peticion-ajena.slines");
    let grant = stranger.grant(&request, "/intercambio/ampliacion-ajena.slines", false);
    for (mode, bytes) in [(Mode::Source, request), (Mode::Viewer, grant)] {
        let store = match mode {
            Mode::Source => &desk.source,
            Mode::Viewer => &desk.viewer,
        };
        let incoming = classify(bytes).unwrap();
        let (result, events) =
            capture(|| open_exchange(&store.open().any(), &desk.clock, incoming).map(|_| ()));
        assert_eq!(result, Err(AppError::Protocol(Error::UnknownReceipt)));
        let missing = named(&events, "exchange.case_missing");
        assert_eq!(missing.len(), 1, "{mode:?}");
        assert_eq!(missing[0]["level"], "WARN");
        assert_eq!(missing[0]["error_code"], "PROTO_UNKNOWN_RECEIPT");
    }
}

/// Archivos en memoria con uno de `size` bytes en `path`.
fn files_with(path: &Path, size: usize) -> MemoryFiles {
    let files = MemoryFiles::default();
    files.write_new(path, &vec![b'a'; size]).unwrap();
    files
}

/// La lectura acaba en `error` con un único aviso de ese motivo y límite.
fn assert_read_rejected<T>(
    read: impl FnOnce() -> Result<T, AppError>,
    error: AppError,
    reason: &str,
    limit: usize,
) {
    let code = if reason == "limit" {
        "PROTO_LIMIT"
    } else {
        "APP_INPUT"
    };
    let (result, events) = capture(|| read().map(|_| ()));
    assert_eq!(result, Err(error));
    let rejected = named(&events, "file.read_rejected");
    assert_eq!(rejected.len(), 1, "{reason}");
    assert_eq!(rejected[0]["level"], "WARN");
    assert_eq!(rejected[0]["reason"], reason);
    assert_eq!(rejected[0]["limit"], limit);
    assert_eq!(rejected[0]["error_code"], code);
}

/// Una conversación que supera el límite, o que no se deja leer, se rechaza
/// con el error del importador y no con el del archivo de intercambio.
#[test]
fn transcript_too_large_or_unreadable_is_an_import_error() {
    let path = Path::new("/entrada/conversacion.txt");
    let files = files_with(path, INPUT_LIMIT + 1);
    assert_read_rejected(
        || internals::read_transcript(&files, path),
        AppError::Import(ImportError::Size),
        "limit",
        INPUT_LIMIT,
    );
    let absent = Path::new("/entrada/no-existe.json");
    assert_read_rejected(
        || internals::read_transcript(&files, absent),
        AppError::Import(ImportError::Input),
        "open",
        INPUT_LIMIT,
    );
}

/// La extensión elige el importador, se escriba como se escriba; con
/// cualquier otra el archivo se rechaza por ella, sin llegar a leerlo.
#[test]
fn transcript_extension_chooses_the_importer_whatever_its_case() {
    let whatsapp = b"21/12/26, 9:15 - Iris: Texto ficticio\n".as_slice();
    let telegram = br#"{"name":"Ficticio","type":"personal_chat","id":1,"messages":[{"id":1,"type":"message","date":"2026-12-21T09:15:00","from":"Iris","from_id":"user1","text":"Texto ficticio"}]}"#.as_slice();
    let files = MemoryFiles::default();
    for (name, bytes, profile) in [
        ("/entrada/a.txt", whatsapp, "android"),
        ("/entrada/b.TXT", whatsapp, "android"),
        ("/entrada/c.json", telegram, "telegram"),
        ("/entrada/d.JsOn", telegram, "telegram"),
    ] {
        let path = Path::new(name);
        files.write_new(path, bytes).unwrap();
        let session = internals::read_transcript(&files, path).unwrap();
        assert_eq!(session.profile().token(), profile, "{name}");
    }
    for name in ["/entrada/e.csv", "/entrada/sin-extension", "/entrada/txt"] {
        let path = Path::new(name);
        files.write_new(path, whatsapp).unwrap();
        let (result, events) = capture(|| internals::read_transcript(&files, path).map(|_| ()));
        assert_eq!(result, Err(AppError::Import(ImportError::Input)), "{name}");
        assert_eq!(events.len(), 1, "{name}");
        assert_eq!(events[0]["event_name"], "file.read_rejected");
        assert_eq!(events[0]["level"], "WARN");
        assert_eq!(events[0]["reason"], "extension");
        assert_eq!(events[0]["error_code"], "IMP_INPUT");
    }
}

/// Un archivo leído deja un único evento de detalle con su tamaño.
#[test]
fn log_file_read_is_one_debug_event_with_its_size() {
    let path = Path::new("/entrada/entrega.slines");
    let files = files_with(path, 37);
    let (bytes, events) = capture(|| read_exchange(&files, path));
    assert_eq!(bytes.unwrap().len(), 37);
    assert_eq!(events.len(), 1);
    assert_eq!(events[0]["event_name"], "file.read");
    assert_eq!(events[0]["level"], "DEBUG");
    assert_eq!(events[0]["bytes"], 37);
}

#[test]
fn exchange_file_too_large_or_unreadable_is_refused_before_reading_it() {
    let path = Path::new("/entrada/entrega.slines");
    let files = files_with(path, DELIVERY_LIMIT + 1);
    assert_read_rejected(
        || read_exchange(&files, path),
        AppError::Protocol(Error::Limit),
        "limit",
        DELIVERY_LIMIT,
    );
    let absent = Path::new("/entrada/no-existe.slines");
    assert_read_rejected(
        || read_exchange(&files, absent),
        AppError::Input,
        "open",
        DELIVERY_LIMIT,
    );
}

/// Almacén de la fuente con el expediente de la mesa y, reservados como su
/// entrega inicial, otros bytes.
fn source_reserving(desk: &Desk, bytes: &[u8]) -> MemoryStore {
    let mut store = MemoryStore::new(Mode::Source);
    let case = desk.source.load_source(&desk.id).unwrap();
    let operation_id = OperationId::initial();
    let reservation = Reservation {
        operation_id: &operation_id,
        kind: Operation::Initial,
        bytes,
    };
    store.save_source(&case, Some(reservation)).unwrap();
    store
}

/// La fuente comprueba de nuevo lo que reservó antes de enseñarlo: lo que no
/// es un documento, lo que no es una entrega y lo que firmó otra clave son
/// fallos de integridad de datos propios, con un único error y su paso.
#[test]
fn retry_of_a_reserved_delivery_that_does_not_verify_is_an_integrity_error() {
    let mut desk = Desk::new();
    let (_, request) = desk.ask(1, "/intercambio/peticion.slines");
    let stranger = Desk::new();
    let foreign = stranger.files.contents(Path::new(INITIAL)).unwrap();
    for (bytes, step, error) in [
        (b"{}".as_slice(), "document", Error::Format),
        (request.as_slice(), "verify", Error::Format),
        (foreign.as_slice(), "verify", Error::Signature),
    ] {
        let store = source_reserving(&desk, bytes);
        let initial = OperationId::initial();
        let (result, events) =
            capture(|| preview_retry(&store.open().any(), &desk.id, &initial).map(|_| ()));
        assert_eq!(result, Err(error.into()), "{step}");
        let mismatch = named(&events, "delivery.retry_mismatch");
        assert_eq!(mismatch.len(), 1, "{step}");
        assert_eq!(mismatch[0]["level"], "ERROR");
        assert_eq!(mismatch[0]["mode"], "source");
        assert_eq!(mismatch[0]["step"], step);
        assert_eq!(mismatch[0]["error_code"], error.code());
        // Datos propios: ningún aviso de archivo ajeno rechazado.
        assert!(
            events.iter().all(|event| event["level"] != "WARN"),
            "{step}"
        );
    }
}

/// Una entrega auténtica del mismo expediente, pero que no es la que el
/// expediente volvería a emitir para esa salida, tampoco se enseña: supera
/// la firma y la frena la comparación con lo que el expediente emite.
#[test]
fn retry_preview_of_a_reserved_delivery_the_case_would_not_reissue_is_an_integrity_error() {
    let mut desk = Desk::new();
    let (_, request) = desk.ask(1, "/intercambio/peticion.slines");
    let grant = desk.grant(&request, "/intercambio/ampliacion.slines", false);
    let store = source_reserving(&desk, &grant);
    let initial = OperationId::initial();
    let (result, events) =
        capture(|| preview_retry(&store.open().any(), &desk.id, &initial).map(|_| ()));
    assert_eq!(result, Err(Error::Profile.into()));
    let mismatch = named(&events, "delivery.retry_mismatch");
    assert_eq!(mismatch.len(), 1);
    assert_eq!(mismatch[0]["level"], "ERROR");
    assert_eq!(mismatch[0]["mode"], "source");
    assert_eq!(mismatch[0]["step"], "state");
    assert_eq!(mismatch[0]["error_code"], Error::Profile.code());
}

/// Un almacén abierto solo se presta como el de su modo.
#[test]
fn open_store_is_lent_only_as_the_store_of_its_mode() {
    let mut source = MemoryStore::new(Mode::Source).open();
    assert!(source.source().is_some());
    assert!(source.viewer().is_none());
    let mut viewer = MemoryStore::new(Mode::Viewer).open();
    assert!(viewer.viewer().is_some());
    assert!(viewer.source().is_none());
}

/// Un almacén prestado a un caso de uso que vale en los dos modos dice de
/// cuál de los dos es.
#[test]
fn lent_store_says_which_mode_it_belongs_to() {
    let mut source = MemoryStore::new(Mode::Source);
    assert_eq!(AnyStore::Source(&mut source).mode(), Mode::Source);
    let mut viewer = MemoryStore::new(Mode::Viewer);
    assert_eq!(AnyStore::Viewer(&mut viewer).mode(), Mode::Viewer);
}

/// El ejemplo solo da por rechazada una copia si el lector la rechazó y su
/// lectura es la de antes; cualquier otra cosa es un verificador que aceptó.
#[test]
fn demo_counts_a_copy_as_rejected_only_if_refused_and_nothing_changed() {
    assert_eq!(refused_untouched(true, b"lectura", b"lectura"), Ok(()));
    for (refused, after) in [(false, b"lectura"), (true, b"cambios"), (false, b"cambios")] {
        assert_eq!(
            refused_untouched(refused, b"lectura", after),
            Err(DemoError::VerifierAccepted)
        );
    }
}

/// Cada error se escribe como su código estable, sin más texto.
#[test]
fn port_errors_are_written_as_their_stable_codes() {
    for (error, code) in [
        (VaultError::Phrase, "VAULT_PHRASE"),
        (VaultError::Exists, "VAULT_EXISTS"),
        (VaultError::Open, "VAULT_OPEN"),
        (VaultError::Engine, "VAULT_ENGINE"),
        (VaultError::Mode, "VAULT_MODE"),
        (VaultError::Locked, "VAULT_LOCKED"),
        (VaultError::Write, "VAULT_WRITE"),
        (VaultError::Wipe, "VAULT_WIPE"),
        (VaultError::WipeResidue, "VAULT_WIPE_RESIDUE"),
    ] {
        assert_eq!(error.code(), code);
        assert_eq!(error.to_string(), code);
    }
    for (error, code) in [
        (DuressError::Current, "DURESS_CURRENT"),
        (DuressError::Phrase, "DURESS_PHRASE"),
        (DuressError::Same, "DURESS_SAME"),
        (DuressError::Write, "DURESS_WRITE"),
    ] {
        assert_eq!(error.code(), code);
        assert_eq!(error.to_string(), code);
    }
}

/// El error de la aplicación se escribe con el código de la capa que lo
/// originó, que queda como su causa; una regla propia lleva su nombre y no
/// tiene causa.
#[test]
fn application_error_carries_the_code_and_the_cause_of_its_layer() {
    for (error, written) in [
        (AppError::Protocol(Error::Profile), "PROTO_PROFILE"),
        (AppError::Vault(VaultError::Locked), "VAULT_LOCKED"),
        (AppError::Import(ImportError::Json), "IMP_JSON"),
        (AppError::Codes(CodeError::Digest), "QR_DIGEST"),
    ] {
        assert_eq!(error.to_string(), written);
        let cause = error.source().map(ToString::to_string);
        assert_eq!(cause.as_deref(), Some(written));
    }
    for (error, written) in [
        (AppError::Input, "APP_INPUT"),
        (AppError::Unconfirmed(Confirmation::Wipe), "UI_CONFIRMATION"),
        (AppError::ExchangeKind(Mode::Viewer), "exchange_kind"),
        (AppError::LabelTaken, "label_taken"),
        (AppError::NoImport, "no_import"),
        (AppError::NoReview, "no_review"),
        (AppError::NoDraft, "no_draft"),
        (AppError::PageOutOfRange, "page_out_of_range"),
        (AppError::ModeRequired, "mode_required"),
        (AppError::Directory, "directory"),
        (AppError::Unwatched, "unwatched"),
    ] {
        assert_eq!(error.to_string(), written);
        assert!(error.source().is_none(), "{written}");
    }
}

/// Qué es una salida reservada lo dice el modo del almacén: el lector solo
/// reserva peticiones; en la fuente, la entrega inicial lleva su propio
/// nombre y todo lo demás es una ampliación.
#[test]
fn reserved_output_is_of_the_kind_its_store_and_name_say() {
    let request = OperationId::from_stored("00000000-0000-4000-8000-000000000001".into());
    for (id, mode, kind) in [
        (OperationId::initial(), Mode::Source, Operation::Initial),
        (request.clone(), Mode::Source, Operation::Grant),
        (request, Mode::Viewer, Operation::Request),
        (OperationId::initial(), Mode::Viewer, Operation::Request),
    ] {
        assert_eq!(id.kind(mode), kind, "{id:?} en {mode:?}");
    }
}

/// Los pasos de leer y de escribir un archivo salen en el registro con
/// nombres fijos.
#[test]
fn file_steps_have_fixed_names() {
    let read = [
        ReadStep::Open,
        ReadStep::Metadata,
        ReadStep::NotRegular,
        ReadStep::Read,
        ReadStep::Limit,
    ];
    assert_eq!(
        read.map(ReadStep::name),
        ["open", "metadata", "not_regular", "read", "limit"]
    );
    let write = [
        WriteStep::Prepare,
        WriteStep::Write,
        WriteStep::Publish,
        WriteStep::Confirm,
    ];
    assert_eq!(
        write.map(WriteStep::name),
        ["prepare", "write", "publish", "confirm"]
    );
}
