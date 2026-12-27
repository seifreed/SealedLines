//! Ampliación sobre almacenes en memoria: la fuente revisa, concede o
//! deniega; el lector comprueba la ampliación y la incorpora.
use super::{bench::Resolved as _, desk::Desk};
use crate::{
    ExportResult, OperationId, Output, VaultError,
    grant::{check_decision, deny_request, grant_request},
    import::DeliveryKind,
    policy::TICKET_LIFETIME,
    ports::{CaseIndex as _, SourceStore as _, ViewerStore as _},
    test_support::MemoryStore,
};
use sealedlines_diagnostics::testing::{capture, named};
use sealedlines_protocol::{Decision, Error, ImportResult, Operation};
use std::path::Path;

const REQUEST: &str = "/intercambio/peticion.slines";
const GRANT: &str = "/intercambio/ampliacion.slines";
const APPROVE: Decision = Decision::Approve { confirm_all: false };
const APPROVE_ALL: Decision = Decision::Approve { confirm_all: true };

#[test]
fn grant_review_shows_what_would_be_visible_and_saves_nothing() {
    let mut desk = Desk::new();
    let (_, request) = desk.ask(1, REQUEST);
    let before = desk.source.load_source(&desk.id).unwrap().revision();
    let reviewed = desk.review(&request);
    assert_eq!(reviewed.receipt_id, desk.id);
    assert_eq!(
        reviewed.preview.cumulative(),
        [desk.position(1), desk.position(3)]
    );
    assert!(!reviewed.preview.all_visible());
    assert_eq!(
        desk.source.load_source(&desk.id).unwrap().revision(),
        before
    );
}

/// Conceder la última posición privada exige confirmarlo; denegar, nunca.
#[test]
fn grant_decision_is_checked_before_asking_where_to_save() {
    let mut desk = Desk::new();
    let (_, first) = desk.ask(1, REQUEST);
    let partial = desk.review(&first).preview;
    assert_eq!(check_decision(&partial, APPROVE), Ok(()));
    desk.grant(&first, GRANT, false);
    let (_, last) = desk.ask(2, "/intercambio/ultima.slines");
    let whole = desk.review(&last).preview;
    assert!(whole.all_visible());
    let (refused, events) = capture(|| check_decision(&whole, APPROVE));
    assert_eq!(refused, Err(Error::ConsentRequired.into()));
    assert_eq!(named(&events, "consent.required").len(), 1);
    assert_eq!(check_decision(&whole, APPROVE_ALL), Ok(()));
    assert_eq!(check_decision(&whole, Decision::Deny), Ok(()));
}

#[test]
fn grant_denied_reserves_nothing_and_is_remembered() {
    let mut desk = Desk::new();
    let (_, request) = desk.ask(1, REQUEST);
    let reviewed = desk.review(&request);
    assert!(!reviewed.preview.previously_denied());
    let id = desk.id.clone();
    let result = deny_request(&mut desk.source_ports(), &id, reviewed.preview).resolved();
    assert_eq!(result, Ok(ExportResult::Denied));
    // Solo consta la entrega inicial: denegar no produce ninguna salida.
    assert_eq!(desk.source.outputs(&id).unwrap().len(), 1);
    assert!(desk.review(&request).preview.previously_denied());
}

#[test]
fn grant_approved_is_reserved_written_and_incorporated_by_the_viewer() {
    let mut desk = Desk::new();
    let (operation_id, request) = desk.ask(1, REQUEST);
    let grant = desk.grant(&request, GRANT, false);
    // La ampliación lleva el nombre de la petición a la que responde.
    assert_eq!(
        desk.source.reserved(&desk.id, &operation_id).unwrap(),
        grant
    );
    // Cada salida se reserva diciendo lo que es.
    let kind_in = |store: &MemoryStore, operation_id: &OperationId| {
        store.reserved_kind(&desk.id, operation_id)
    };
    let initial = OperationId::initial();
    assert_eq!(kind_in(&desk.source, &initial), Some(Operation::Initial));
    assert_eq!(
        kind_in(&desk.viewer, &operation_id),
        Some(Operation::Request)
    );
    assert_eq!(kind_in(&desk.source, &operation_id), Some(Operation::Grant));
    let delivery = desk.open(&grant);
    assert_eq!(delivery.kind(), DeliveryKind::Grant);
    assert_eq!(delivery.receipt_id(), desk.id);
    assert_eq!(delivery.positions(), [desk.position(1)]);
    // Abrirla no la incorpora.
    let stored = desk.viewer.load_viewer(&desk.id).unwrap();
    assert!(stored.check_request(desk.position(1)).is_ok());
    let accepted = desk.accept(&grant);
    assert_eq!(accepted.result, ImportResult::Applied);
    assert_eq!(accepted.added, [desk.position(1)]);
    let again = desk.accept(&grant);
    assert_eq!(again.result, ImportResult::AlreadyApplied);
    assert!(again.added.is_empty());
}

/// Lo que comprueba el lector al abrir una ampliación deja un evento de
/// detalle y ningún aviso.
#[test]
fn grant_opened_by_the_viewer_is_one_debug_event() {
    let mut desk = Desk::new();
    let (_, request) = desk.ask(1, REQUEST);
    let grant = desk.grant(&request, GRANT, false);
    let (kind, events) = capture(|| desk.open(&grant).kind());
    assert_eq!(kind, DeliveryKind::Grant);
    let previewed = named(&events, "delivery.previewed");
    assert_eq!(previewed.len(), 1);
    assert_eq!(previewed[0]["level"], "DEBUG");
    assert_eq!(previewed[0]["result"], "applied");
    assert_eq!(previewed[0]["bytes"], grant.len());
    assert!(
        events
            .iter()
            .all(|e| e["level"] != "WARN" && e["level"] != "ERROR")
    );
}

/// Una vista revisada que ya caducó no firma ni reserva nada.
#[test]
fn grant_with_a_stale_review_signs_and_reserves_nothing() {
    let mut desk = Desk::new();
    let (operation_id, request) = desk.ask(1, REQUEST);
    let reviewed = desk.review(&request);
    desk.clock.advance(TICKET_LIFETIME);
    let id = desk.id.clone();
    let output = Output::File(Path::new(GRANT));
    let result = grant_request(
        &mut desk.source_ports(),
        &id,
        reviewed.preview,
        false,
        output,
    )
    .resolved();
    assert_eq!(result, Err(Error::StalePreview.into()));
    assert_eq!(
        desk.source.reserved(&id, &operation_id).err(),
        Some(VaultError::Open)
    );
    assert_eq!(desk.files.contents(Path::new(GRANT)), None);
}

/// Conceder como códigos reserva la ampliación sin escribir ningún archivo.
#[test]
fn grant_shown_as_codes_is_reserved_and_writes_no_file() {
    let mut desk = Desk::new();
    let (operation_id, request) = desk.ask(1, REQUEST);
    let reviewed = desk.review(&request);
    let id = desk.id.clone();
    let result = grant_request(
        &mut desk.source_ports(),
        &id,
        reviewed.preview,
        false,
        Output::Codes,
    )
    .resolved();
    assert_eq!(
        result,
        Ok(ExportResult::Reserved {
            receipt_id: id.clone(),
            operation_id: operation_id.clone(),
        })
    );
    let outputs = desk.source.outputs(&id).unwrap();
    let granted = outputs
        .iter()
        .find(|output| output.operation_id == operation_id)
        .unwrap();
    assert!(!granted.written);
}
