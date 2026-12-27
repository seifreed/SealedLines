//! Entregas que abre el lector: el resultado de aceptarlas dice si cambiaron
//! el expediente, también cuando la entrega es la inicial.
use super::desk::{Desk, INITIAL};
use crate::{
    AppError, Mode,
    import::{
        Accepted, DeliveryKind, IncomingDelivery, OpenedExchange, accept_delivery, classify,
        open_exchange,
    },
    ports::ViewerStore as _,
    request::compare_receipt,
    test_support::{FakeClock, MemoryStore},
};
use sealedlines_diagnostics::testing::{capture, named};
use sealedlines_protocol::test_support::{TestEntropy, second_initial};
use sealedlines_protocol::{
    Comparison, Decision, Error, FrozenLine, ImportResult, SourceCase,
    test_support::SystemTimed as _,
};
use std::path::Path;

/// Entrega inicial ficticia de un tramo de tres mensajes que revela el tercero.
fn initial_delivery() -> Vec<u8> {
    issued_initial().1
}
/// La fuente ficticia que emitió esa entrega inicial, y la entrega.
fn issued_initial() -> (SourceCase, Vec<u8>) {
    let draft = (1..=3)
        .map(|n| FrozenLine {
            alias: "A".into(),
            text: format!("Mensaje ficticio {n}"),
        })
        .collect();
    let mut source =
        SourceCase::new_v2(draft, "Destino ficticio".into(), &mut TestEntropy).unwrap();
    let preview = source
        .preview_initial_now(&[source.position_of(3)])
        .unwrap();
    let approve = Decision::Approve { confirm_all: false };
    let initial = source.decide_now(preview, approve).unwrap().unwrap();
    (source, initial)
}

/// El archivo, abierto con el almacén dado.
fn opened(store: &MemoryStore, bytes: &[u8]) -> Result<OpenedExchange, AppError> {
    let incoming = classify(bytes.to_vec()).unwrap();
    open_exchange(&store.open().any(), &FakeClock::new(), incoming)
}
/// La entrega que el lector tiene delante tras abrir el archivo.
fn open_delivery(store: &MemoryStore, bytes: &[u8]) -> IncomingDelivery {
    match opened(store, bytes) {
        Ok(OpenedExchange::Delivery(delivery)) => delivery,
        Ok(OpenedExchange::Request(_)) => panic!("El lector no abre peticiones"),
        Err(error) => panic!("La entrega debe abrirse: {error:?}"),
    }
}
/// El lector abre el archivo, revisa la entrega y la acepta.
fn open_and_accept(store: &mut MemoryStore, bytes: &[u8]) -> (Accepted, Vec<u16>) {
    let delivery = open_delivery(store, bytes);
    assert_eq!(delivery.kind(), DeliveryKind::Initial);
    let accepted = accept_delivery(store, &delivery).unwrap();
    (accepted, delivery.positions().to_vec())
}

/// Aceptar una entrega deja un evento de detalle con su resultado y su
/// tamaño, sea la inicial o una ampliación, y lo que ya estaba se dice.
#[test]
fn log_accepted_delivery_is_one_debug_event_with_its_result_and_size() {
    let mut desk = Desk::new();
    let initial = desk.files.contents(Path::new(INITIAL)).unwrap();
    let (_, request) = desk.ask(1, "/intercambio/peticion.slines");
    let grant = desk.grant(&request, "/intercambio/ampliacion.slines", false);
    for (bytes, event, result) in [
        (&grant, "delivery.accept_grant", "applied"),
        (&grant, "delivery.accept_grant", "already_applied"),
        (&initial, "delivery.accept_initial", "already_applied"),
    ] {
        let delivery = desk.open(bytes);
        let (accepted, events) = capture(|| accept_delivery(&mut desk.viewer, &delivery));
        assert_eq!(accepted.unwrap().result.token(), result);
        let detail = named(&events, event);
        assert_eq!(detail.len(), 1, "{event} {result}");
        assert_eq!(detail[0]["level"], "DEBUG");
        assert_eq!(detail[0]["result"], result);
        assert_eq!(detail[0]["bytes"], bytes.len());
    }
    // La inicial, en un almacén que aún no la tiene.
    let mut store = MemoryStore::new(Mode::Viewer);
    let delivery = open_delivery(&store, &initial);
    let (_, events) = capture(|| accept_delivery(&mut store, &delivery));
    let detail = named(&events, "delivery.accept_initial");
    assert_eq!(detail.len(), 1);
    assert_eq!(detail[0]["result"], "applied");
    assert_eq!(detail[0]["bytes"], initial.len());
}

/// El archivo se lee como sobre una vez, al abrirlo, y quien lo acepta no
/// vuelve a leerlo. Cada paso comprueba las firmas una vez: abrir, aceptar
/// y, si el expediente ya existe, además la que hace restaurarlo.
#[test]
fn delivery_envelope_is_read_once_and_each_step_verifies_it_once() {
    let bytes = initial_delivery();
    let mut store = MemoryStore::new(Mode::Viewer);
    let counted = |events: &[_]| {
        let envelopes = named(events, "document.read")
            .iter()
            .filter(|event| event["kind"] == "envelope")
            .count();
        (envelopes, named(events, "signature.verified").len())
    };
    let (delivery, events) = capture(|| open_delivery(&store, &bytes));
    assert_eq!(counted(&events), (1, 1));
    let (accepted, events) = capture(|| accept_delivery(&mut store, &delivery));
    assert_eq!(accepted.unwrap().result, ImportResult::Applied);
    assert_eq!(counted(&events), (0, 1));
    // Ya existe: restaurarlo lee y comprueba el sobre guardado, y la
    // entrega que llega se comprueba una vez, no dos.
    let (accepted, events) = capture(|| accept_delivery(&mut store, &delivery));
    assert_eq!(accepted.unwrap().result, ImportResult::AlreadyApplied);
    assert_eq!(counted(&events), (1, 2));
}

#[test]
fn delivery_initial_accepted_adds_what_it_reveals() {
    let bytes = initial_delivery();
    let mut store = MemoryStore::new(Mode::Viewer);
    let (first, revealed) = open_and_accept(&mut store, &bytes);
    assert_eq!(first.result, ImportResult::Applied);
    assert_eq!(revealed.len(), 1);
    assert_eq!(first.added, revealed);
}

/// El mismo archivo otra vez: ya estaba incorporado y nada es nuevo.
#[test]
fn delivery_initial_reopened_reports_that_nothing_changed() {
    let bytes = initial_delivery();
    let mut store = MemoryStore::new(Mode::Viewer);
    let (_, _) = open_and_accept(&mut store, &bytes);
    let (second, _) = open_and_accept(&mut store, &bytes);
    assert_eq!(second.result, ImportResult::AlreadyApplied);
    assert!(second.added.is_empty());
}

#[test]
fn delivery_initial_reopened_after_comparing_keeps_the_comparison() {
    let bytes = initial_delivery();
    let mut store = MemoryStore::new(Mode::Viewer);
    let (_, _) = open_and_accept(&mut store, &bytes);
    let id = open_delivery(&store, &bytes).receipt_id().to_owned();
    assert_eq!(
        compare_receipt(&mut store, &id, &id).unwrap().result,
        Comparison::Matched
    );
    let (again, _) = open_and_accept(&mut store, &bytes);
    assert_eq!(again.result, ImportResult::AlreadyApplied);
    assert_eq!(crate::cases::check_exchange(&store, &id), Ok(()));
    let reopened = store.load_viewer(&id).unwrap();
    assert_eq!(reopened.comparison(), Comparison::Matched);
}

/// Una entrega inicial, el lector que la aceptó y una petición que ese lector hizo
/// sobre una posición que no se le reveló.
fn delivery_and_request() -> (Vec<u8>, MemoryStore, Vec<u8>) {
    let initial = initial_delivery();
    let mut viewer = MemoryStore::new(Mode::Viewer);
    let (_, revealed) = open_and_accept(&mut viewer, &initial);
    let id = open_delivery(&viewer, &initial).receipt_id().to_owned();
    let mut case = viewer.load_viewer(&id).unwrap();
    let hidden = (1..=16)
        .find(|position| !revealed.contains(position))
        .unwrap();
    let request = case.make_request(hidden, &mut TestEntropy).unwrap();
    (initial, viewer, request)
}

/// Qué abre cada modo es una sola regla: la fuente, peticiones; el lector,
/// entregas y ampliaciones. Lo demás se rechaza.
#[test]
fn exchange_source_does_not_open_a_delivery() {
    let (initial, _, _) = delivery_and_request();
    let source = MemoryStore::new(Mode::Source);
    assert_eq!(
        opened(&source, &initial).err(),
        Some(AppError::ExchangeKind(Mode::Source))
    );
}

#[test]
fn exchange_viewer_does_not_open_a_request() {
    let (_, viewer, request) = delivery_and_request();
    assert_eq!(
        opened(&viewer, &request).err(),
        Some(AppError::ExchangeKind(Mode::Viewer))
    );
}

/// El rechazo consta una vez, con el modo, lo que el archivo dice ser y su
/// tamaño; nada de su contenido.
#[test]
fn exchange_of_a_kind_the_mode_does_not_open_is_one_warning() {
    let (initial, viewer, request) = delivery_and_request();
    let source = MemoryStore::new(Mode::Source);
    for (store, bytes, mode, kind) in [
        (&source, &initial, "source", "initial"),
        (&viewer, &request, "viewer", "request"),
    ] {
        let incoming = classify(bytes.clone()).unwrap();
        assert_eq!(incoming.kind().as_str(), kind);
        assert_eq!(incoming.size(), bytes.len());
        let (_, events) = capture(|| opened(store, bytes).map(|_| ()));
        let rejected = named(&events, "exchange.kind_rejected");
        assert_eq!(rejected.len(), 1, "{mode}");
        assert_eq!(rejected[0]["level"], "WARN");
        assert_eq!(rejected[0]["mode"], mode);
        assert_eq!(rejected[0]["kind"], kind);
        assert_eq!(rejected[0]["bytes"], bytes.len());
    }
}

/// Una petición en la fuente pasa la regla: lo que falla después es que
/// este almacén no tiene ese expediente, y eso es lo que se dice.
#[test]
fn exchange_request_for_a_case_the_source_does_not_keep_is_an_unknown_receipt() {
    let (_, _, request) = delivery_and_request();
    let source = MemoryStore::new(Mode::Source);
    assert_eq!(
        opened(&source, &request).err(),
        Some(AppError::Protocol(Error::UnknownReceipt))
    );
}

/// Una ampliación válida que llega a un lector sin la entrega inicial de ese
/// recibo: falta el expediente, no el almacén.
#[test]
fn exchange_grant_for_a_case_the_viewer_does_not_keep_is_an_unknown_receipt() {
    let (mut source, initial) = issued_initial();
    let mut viewer = MemoryStore::new(Mode::Viewer);
    open_and_accept(&mut viewer, &initial);
    let mut case = viewer.load_viewer(source.receipt_id()).unwrap();
    // El primer mensaje del tramo: existe y no se reveló.
    let request = case
        .make_request(source.position_of(1), &mut TestEntropy)
        .unwrap();
    let preview = source.preview_request_now(&request).unwrap();
    let approve = Decision::Approve { confirm_all: false };
    let grant = source.decide_now(preview, approve).unwrap().unwrap();
    let elsewhere = MemoryStore::new(Mode::Viewer);
    assert_eq!(
        opened(&elsewhere, &grant).err(),
        Some(AppError::Protocol(Error::UnknownReceipt))
    );
}

/// Otra entrega inicial del mismo recibo, bien firmada, no es la que abrió
/// el expediente: se rechaza y el expediente queda como estaba.
#[test]
fn delivery_second_initial_of_the_same_receipt_is_a_conflict() {
    let (source, bytes) = issued_initial();
    let mut store = MemoryStore::new(Mode::Viewer);
    let (_, revealed) = open_and_accept(&mut store, &bytes);
    let positions = [source.position_of(1), source.position_of(3)];
    let second = second_initial(&source, &positions).unwrap();
    let delivery = open_delivery(&store, &second);
    let id = delivery.receipt_id().to_owned();
    let before = store.load_viewer(&id).unwrap().snapshot().unwrap().to_vec();
    assert_eq!(
        accept_delivery(&mut store, &delivery).err(),
        Some(AppError::Protocol(Error::ReceiptConflict))
    );
    let after = store.load_viewer(&id).unwrap();
    assert_eq!(*after.snapshot().unwrap(), *before);
    assert_eq!(revealed.len(), 1);
}
