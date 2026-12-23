//! Entregas que abre el lector: el resultado de aceptarlas dice si cambiaron
//! el expediente, también cuando la entrega es la inicial.
use crate::{
    Mode,
    import::{Accepted, DeliveryKind, accept_delivery, classify, open_delivery},
    request::compare_receipt,
    test_support::MemoryStore,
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

/// El lector abre el archivo, revisa la entrega y la acepta.
fn open_and_accept(store: &mut MemoryStore, bytes: &[u8]) -> (Accepted, Vec<u16>) {
    let delivery = open_delivery(store, classify(bytes.to_vec()).unwrap()).unwrap();
    assert_eq!(delivery.kind, DeliveryKind::Initial);
    let accepted = accept_delivery(store, &delivery).unwrap();
    (accepted, delivery.positions)
}

#[test]
fn delivery_initial_reopened_reports_that_nothing_changed() {
    let bytes = initial_delivery();
    let mut store = MemoryStore::new(Mode::Viewer);
    let (first, revealed) = open_and_accept(&mut store, &bytes);
    assert_eq!(first.result, ImportResult::Applied);
    assert_eq!(revealed.len(), 1);
    assert_eq!(first.added, revealed);
    // El mismo archivo otra vez: ya estaba incorporado y nada es nuevo.
    let (second, _) = open_and_accept(&mut store, &bytes);
    assert_eq!(second.result, ImportResult::AlreadyApplied);
    assert!(second.added.is_empty());
}

#[test]
fn delivery_initial_reopened_after_comparing_keeps_the_comparison() {
    let bytes = initial_delivery();
    let mut store = MemoryStore::new(Mode::Viewer);
    let (_, _) = open_and_accept(&mut store, &bytes);
    let id = open_delivery(&store, classify(bytes.clone()).unwrap())
        .unwrap()
        .receipt_id;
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
