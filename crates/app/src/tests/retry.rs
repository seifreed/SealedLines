//! Salidas ya reservadas: qué se enseña antes de exportarlas otra vez, qué
//! se escribe y qué se rechaza porque el expediente ya no las emitiría o
//! porque lo guardado no concuerda con él.
use super::bench::Bench;
use super::desk::{Desk, INITIAL, written};
use crate::{
    AppError, ExportResult, Mode, OperationId, Output, Reservation,
    initial::preview_initial,
    ports::{AnyStore, CaseIndex as _, CodeDrawer, Exchange, SourceStore as _, ViewerStore as _},
    request::cancel_request,
    retry::{RetryPreview, preview_retry, reserved_codes, retry_export},
    test_support::MemoryStore,
};
use sealedlines_diagnostics::testing::{capture, named};
use sealedlines_protocol::{
    Error, FrozenLine, Operation, VisibleLine,
    codes::{CodeError, MAX_TRANSFER, Matrix},
};
use std::path::Path;

const REQUEST: &str = "/intercambio/peticion.slines";
const GRANT: &str = "/intercambio/ampliacion.slines";
const COPY: &str = "/intercambio/copia.slines";

/// Posiciones a la vista de un tramo.
fn revealed(lines: &[VisibleLine]) -> Vec<u16> {
    lines
        .iter()
        .filter_map(|line| match line {
            VisibleLine::Revealed { position, .. } => Some(*position),
            VisibleLine::Private { .. } => None,
        })
        .collect()
}

/// [`retry_export`] sobre el almacén dado, hacia `output`.
fn retry(
    desk: &mut Desk,
    mode: Mode,
    operation_id: &OperationId,
    output: Output<'_>,
) -> Result<ExportResult, AppError> {
    let id = desk.id.clone();
    let mut store = match mode {
        Mode::Source => AnyStore::Source(&mut desk.source),
        Mode::Viewer => AnyStore::Viewer(&mut desk.viewer),
    };
    let mut ports = Exchange {
        store: &mut store,
        files: &desk.files,
        clock: &desk.clock,
        entropy: &mut desk.entropy,
    };
    retry_export(&mut ports, &id, operation_id, output)
}

#[test]
fn retry_preview_of_a_request_names_the_position_it_asks_for() {
    let mut desk = Desk::new();
    let (operation_id, _) = desk.ask(1, REQUEST);
    let preview = preview_retry(&desk.viewer.open().any(), &desk.id, &operation_id);
    let Ok(RetryPreview::Request { position }) = preview else {
        panic!("La petición reservada debe poder enseñarse");
    };
    assert_eq!(position, desk.position(1));
}

/// La vista de una entrega reservada enseña el tramo con solo lo que esa
/// entrega revela, sea la inicial o una ampliación.
#[test]
fn retry_preview_of_a_delivery_shows_only_what_that_delivery_reveals() {
    let mut desk = Desk::new();
    let (request_id, request) = desk.ask(1, REQUEST);
    desk.grant(&request, GRANT, false);
    for (operation_id, ordinal) in [(OperationId::initial(), 3), (request_id, 1)] {
        let preview = preview_retry(&desk.source.open().any(), &desk.id, &operation_id);
        let Ok(RetryPreview::Delivery { lines, positions }) = preview else {
            panic!("La entrega reservada debe poder enseñarse");
        };
        assert_eq!(positions, [desk.position(ordinal)]);
        assert_eq!(lines.len(), 3);
        assert_eq!(revealed(&lines), positions);
    }
}

/// Lo que no se va a poder exportar se rechaza antes de enseñar nada: es el
/// estado del expediente, no un fallo, y no deja constancia.
#[test]
fn retry_of_a_cancelled_request_is_refused_before_and_at_the_export() {
    let mut desk = Desk::new();
    let (operation_id, _) = desk.ask(1, REQUEST);
    let (id, position) = (desk.id.clone(), desk.position(1));
    cancel_request(&mut desk.viewer, &id, position).unwrap();
    let (preview, events) =
        capture(|| preview_retry(&desk.viewer.open().any(), &id, &operation_id).map(|_| ()));
    assert_eq!(preview, Err(Error::RequestMismatch.into()));
    assert!(named(&events, "delivery.retry_mismatch").is_empty());
    let output = Output::File(Path::new(COPY));
    assert_eq!(
        retry(&mut desk, Mode::Viewer, &operation_id, output),
        Err(Error::RequestMismatch.into())
    );
    assert_eq!(desk.files.contents(Path::new(COPY)), None);
}

#[test]
fn retry_of_an_output_the_store_never_reserved_is_the_store_failure() {
    let mut desk = Desk::new();
    let unknown = OperationId::from_stored("salida-que-no-consta".into());
    let preview = preview_retry(&desk.source.open().any(), &desk.id, &unknown).map(|_| ());
    assert_eq!(preview, Err(AppError::Vault(crate::VaultError::Open)));
    let output = Output::File(Path::new(COPY));
    assert_eq!(
        retry(&mut desk, Mode::Source, &unknown, output),
        Err(AppError::Vault(crate::VaultError::Open))
    );
}

/// Exportar otra vez escribe los mismos bytes, sin firmar de nuevo.
#[test]
fn retry_writes_the_reserved_bytes_again_in_either_mode() {
    let mut desk = Desk::new();
    let (request_id, request) = desk.ask(1, REQUEST);
    let again = retry(
        &mut desk,
        Mode::Viewer,
        &request_id,
        Output::File(Path::new(COPY)),
    );
    assert_eq!(written(again.unwrap()), (desk.id.clone(), request_id));
    assert_eq!(desk.files.contents(Path::new(COPY)), Some(request));
    let initial = desk.files.contents(Path::new(INITIAL));
    let second = "/intercambio/inicial-copia.slines";
    let again = retry(
        &mut desk,
        Mode::Source,
        &OperationId::initial(),
        Output::File(Path::new(second)),
    );
    assert!(matches!(again, Ok(ExportResult::Written { .. })));
    assert_eq!(desk.files.contents(Path::new(second)), initial);
}

#[test]
fn retry_as_codes_leaves_the_output_reserved_and_writes_no_file() {
    let mut desk = Desk::new();
    let outputs = desk.source.outputs(&desk.id).unwrap();
    let files = desk.files.count();
    let result = retry(
        &mut desk,
        Mode::Source,
        &OperationId::initial(),
        Output::Codes,
    );
    assert_eq!(
        result,
        Ok(ExportResult::Reserved {
            receipt_id: desk.id.clone(),
            operation_id: OperationId::initial(),
        })
    );
    assert_eq!(desk.source.outputs(&desk.id).unwrap(), outputs);
    assert_eq!(desk.files.count(), files);
}

/// Una entrega escrita en un archivo puede no caber en códigos: repetirla
/// así se rechaza al pedirlo, no más tarde al dibujarla.
#[test]
fn retry_as_codes_of_a_delivery_too_large_for_them_is_refused() {
    let mut bench = Bench::new();
    let draft: Vec<FrozenLine> = (0..40)
        .map(|_| FrozenLine {
            alias: "A".into(),
            text: "x".repeat(sealedlines_protocol::TEXT_LIMIT),
        })
        .collect();
    let chosen: Vec<u16> = (1..=40).collect();
    let label = "Destino ficticio".into();
    let (source, preview) = preview_initial(&mut bench.ports(), draft, label, &chosen).unwrap();
    let issued = bench.issue(source, preview, Output::File(Path::new(INITIAL)), true);
    let (id, operation_id) = written(issued.unwrap());
    let size = bench.files.contents(Path::new(INITIAL)).unwrap().len();
    assert!(size > MAX_TRANSFER);
    let (result, events) = capture(|| {
        let mut ports = Exchange {
            store: &mut AnyStore::Source(&mut bench.store),
            files: &bench.files,
            clock: &bench.clock,
            entropy: &mut bench.entropy,
        };
        retry_export(&mut ports, &id, &operation_id, Output::Codes)
    });
    assert_eq!(result, Err(AppError::Codes(CodeError::TooLarge)));
    let rejected = named(&events, "codes.rejected");
    assert_eq!(rejected.len(), 1);
    assert_eq!(rejected[0]["level"], "WARN");
    assert_eq!(rejected[0]["reason"], "size");
    assert_eq!(rejected[0]["bytes"], size);
    assert_eq!(rejected[0]["limit"], MAX_TRANSFER);
    assert_eq!(rejected[0]["error_code"], "QR_TOO_LARGE");
    // En un archivo sí se repite.
    let again = bench.retry(&id, Path::new(COPY));
    assert!(matches!(again, ExportResult::Written { .. }));
}

/// Almacén del lector con el expediente de la mesa y, reservados bajo el
/// nombre de su petición, otros bytes.
fn viewer_reserving(desk: &Desk, operation_id: &OperationId, bytes: &[u8]) -> MemoryStore {
    let mut store = MemoryStore::new(Mode::Viewer);
    let case = desk.viewer.load_viewer(&desk.id).unwrap();
    let reservation = Reservation {
        operation_id,
        kind: Operation::Request,
        bytes,
    };
    store.save_viewer(&case, Some(reservation)).unwrap();
    store
}

/// Una salida reservada que no concuerda con el expediente es un fallo de
/// integridad de datos propios: un único error con el paso.
#[test]
fn retry_of_a_reserved_request_that_does_not_match_the_case_is_an_integrity_error() {
    let mut desk = Desk::new();
    let (operation_id, _) = desk.ask(1, REQUEST);
    // Una petición de verdad, pero de otra posición.
    let (_, other) = desk.ask(2, "/intercambio/otra-peticion.slines");
    let initial = desk.files.contents(Path::new(INITIAL)).unwrap();
    for (bytes, step, error) in [
        (b"{}".as_slice(), "document", Error::Format),
        (initial.as_slice(), "slot", Error::Format),
        (other.as_slice(), "state", Error::RequestMismatch),
    ] {
        let store = viewer_reserving(&desk, &operation_id, bytes);
        let id = desk.id.clone();
        let preview =
            capture(|| preview_retry(&store.open().any(), &id, &operation_id).map(|_| ()));
        // Exportarla aplica la misma regla, con el mismo paso.
        desk.viewer = store;
        let output = Output::File(Path::new(COPY));
        let export = capture(|| retry(&mut desk, Mode::Viewer, &operation_id, output).map(|_| ()));
        for (result, events) in [preview, export] {
            assert_eq!(result, Err(error.into()), "{step}");
            let mismatch = named(&events, "delivery.retry_mismatch");
            assert_eq!(mismatch.len(), 1, "{step}");
            assert_eq!(mismatch[0]["level"], "ERROR");
            assert_eq!(mismatch[0]["mode"], "viewer");
            assert_eq!(mismatch[0]["step"], step);
            assert_eq!(mismatch[0]["error_code"], error.code());
        }
        assert_eq!(desk.files.contents(Path::new(COPY)), None, "{step}");
    }
}

/// La fuente no deja de emitir lo que firmó: una ampliación reservada que su
/// expediente no reconoce es daño propio y consta, al enseñarla y al
/// exportarla, a diferencia de la petición que el lector canceló.
#[test]
fn retry_of_a_reserved_grant_the_source_case_never_issued_is_an_integrity_error() {
    let mut desk = Desk::new();
    let (operation_id, request) = desk.ask(1, REQUEST);
    let before = desk.source.load_source(&desk.id).unwrap();
    let grant = desk.grant(&request, GRANT, false);
    // El expediente de antes de conceder, con la ampliación reservada.
    let mut store = MemoryStore::new(Mode::Source);
    let reservation = Reservation {
        operation_id: &operation_id,
        kind: Operation::Grant,
        bytes: &grant,
    };
    store.save_source(&before, Some(reservation)).unwrap();
    desk.source = store;
    let id = desk.id.clone();
    let output = Output::File(Path::new(COPY));
    let preview = capture(|| preview_retry(&desk.source.open().any(), &id, &operation_id).err());
    let export = capture(|| retry(&mut desk, Mode::Source, &operation_id, output).err());
    for (result, events) in [preview, export] {
        assert_eq!(result, Some(Error::RequestMismatch.into()));
        let mismatch = named(&events, "delivery.retry_mismatch");
        assert_eq!(mismatch.len(), 1);
        assert_eq!(mismatch[0]["level"], "ERROR");
        assert_eq!(mismatch[0]["mode"], "source");
        assert_eq!(mismatch[0]["step"], "state");
        assert_eq!(mismatch[0]["error_code"], "PROTO_REQUEST_MISMATCH");
    }
    assert_eq!(desk.files.contents(Path::new(COPY)), None);
}

/// Dibuja cada trama como un código de un solo módulo.
struct OneModule;
impl CodeDrawer for OneModule {
    fn draw(&self, _frame: &[u8]) -> Result<Matrix, CodeError> {
        Ok(Matrix {
            size: 1,
            dark: vec![true],
        })
    }
}

#[test]
fn reserved_output_is_drawn_as_codes_with_its_kind_and_size() {
    let mut desk = Desk::new();
    let (operation_id, request) = desk.ask(1, REQUEST);
    let codes = reserved_codes(&desk.viewer, &OneModule, &desk.id, &operation_id).unwrap();
    assert_eq!(codes.kind, Operation::Request);
    assert_eq!(codes.size, request.len());
    assert!(!codes.frames.is_empty());
    let initial = desk.files.contents(Path::new(INITIAL)).unwrap();
    let codes =
        reserved_codes(&desk.source, &OneModule, &desk.id, &OperationId::initial()).unwrap();
    assert_eq!(codes.kind, Operation::Initial);
    assert_eq!(codes.size, initial.len());
    let unknown = OperationId::from_stored("salida-que-no-consta".into());
    assert!(reserved_codes(&desk.source, &OneModule, &desk.id, &unknown).is_err());
}
