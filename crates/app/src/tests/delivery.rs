//! Entregas que abre el lector: el resultado de aceptarlas dice si cambiaron
//! el expediente, también cuando la entrega es la inicial.
use crate::{
    AppError, Mode,
    import::{
        Accepted, DeliveryKind, IncomingDelivery, OpenedExchange, accept_delivery, classify,
        open_exchange,
    },
    ports::CaseStore,
    request::compare_receipt,
    test_support::{FakeClock, MemoryStore},
};
use sealedlines_protocol::{
    Comparison, Decision, FrozenLine, ImportResult, SourceCase, test_support::SystemTimed as _,
};

/// Entrega inicial ficticia de un tramo de tres mensajes que revela el tercero.
fn initial_delivery() -> Vec<u8> {
    let draft = (1..=3)
        .map(|n| FrozenLine {
            alias: "A".into(),
            text: format!("Mensaje ficticio {n}"),
        })
        .collect();
    let mut source = SourceCase::new_v2(draft, "Destino ficticio".into()).unwrap();
    let preview = source
        .preview_initial_now(&[source.position_of(3)])
        .unwrap();
    let approve = Decision::Approve { confirm_all: false };
    source.decide_now(preview, approve).unwrap().unwrap()
}

/// El archivo, abierto con el almacén dado.
fn opened(store: &dyn CaseStore, bytes: &[u8]) -> Result<OpenedExchange, AppError> {
    open_exchange(store, &FakeClock::new(), classify(bytes.to_vec()).unwrap())
}
/// La entrega que el lector tiene delante tras abrir el archivo.
fn open_delivery(store: &dyn CaseStore, bytes: &[u8]) -> IncomingDelivery {
    match opened(store, bytes) {
        Ok(OpenedExchange::Delivery(delivery)) => delivery,
        Ok(OpenedExchange::Request(_)) => panic!("El lector no abre peticiones"),
        Err(error) => panic!("La entrega debe abrirse: {error:?}"),
    }
}
/// El lector abre el archivo, revisa la entrega y la acepta.
fn open_and_accept(store: &mut MemoryStore, bytes: &[u8]) -> (Accepted, Vec<u16>) {
    let delivery = open_delivery(store, bytes);
    assert_eq!(delivery.kind, DeliveryKind::Initial);
    let accepted = accept_delivery(store, &delivery).unwrap();
    (accepted, delivery.positions)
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
    let id = open_delivery(&store, &bytes).receipt_id;
    assert_eq!(
        compare_receipt(&mut store, &id, &id).unwrap(),
        Comparison::Matched
    );
    let (again, _) = open_and_accept(&mut store, &bytes);
    assert_eq!(again.result, ImportResult::AlreadyApplied);
    assert_eq!(crate::cases::check_exchange(&store, &id), Ok(()));
    let reopened = crate::ports::CaseStore::load_viewer(&store, &id).unwrap();
    assert_eq!(reopened.comparison(), Comparison::Matched);
}

/// Una entrega inicial, el lector que la aceptó y una petición que ese lector hizo
/// sobre una posición que no se le reveló.
fn delivery_and_request() -> (Vec<u8>, MemoryStore, Vec<u8>) {
    let initial = initial_delivery();
    let mut viewer = MemoryStore::new(Mode::Viewer);
    let (_, revealed) = open_and_accept(&mut viewer, &initial);
    let id = open_delivery(&viewer, &initial).receipt_id;
    let mut case = viewer.load_viewer(&id).unwrap();
    let hidden = (1..=16)
        .find(|position| !revealed.contains(position))
        .unwrap();
    let request = case.make_request(hidden).unwrap();
    (initial, viewer, request)
}

/// Qué abre cada modo es una sola regla: la fuente, peticiones; el lector,
/// entregas y ampliaciones. Lo demás se rechaza sin tocar el almacén.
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

/// Una petición en la fuente pasa la regla: lo que falla después es que
/// este almacén no tiene ese expediente.
#[test]
fn exchange_source_opens_a_request_and_then_misses_its_case() {
    let (_, _, request) = delivery_and_request();
    let source = MemoryStore::new(Mode::Source);
    assert_eq!(
        opened(&source, &request).err(),
        Some(AppError::Vault(crate::VaultError::Open))
    );
}
