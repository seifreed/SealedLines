//! Formato v2: el cubo entero, sus dos entregas, el relleno y la separación de v1.
use super::*;
use crate::test_support::TestEntropy;

fn expected() -> Value {
    serde_json::from_slice(include_bytes!(
        "../../../../../examples/interop-v2/esperado.json"
    ))
    .unwrap()
}
fn case_v2() -> ViewerCase {
    ViewerCase::open(verify_initial(INITIAL_V2).unwrap())
}
/// Expediente v2 con la petición del ejemplo ya pendiente.
fn case_v2_awaiting_grant() -> ViewerCase {
    let mut case = case_v2();
    let request = read_document(Document::Envelope, REQUEST_V2).unwrap();
    let slot = position(&request["slot"]);
    case.pending
        .insert(request["requestId"].as_str().unwrap().into(), slot);
    case
}
/// Expediente v2 con la ampliación del ejemplo ya incorporada.
fn case_v2_after_grant() -> ViewerCase {
    let mut case = case_v2_awaiting_grant();
    case.incorporate(GRANT_V2).unwrap();
    case
}

#[test]
fn v2_initial_vector_verifies_as_format_two_with_the_expected_receipt() {
    let expected = expected();
    let verified = verify_initial(INITIAL_V2).unwrap();
    assert_eq!(verified.format_version(), 2);
    assert_eq!(verified.receipt_id(), expected["receiptId"]);
    assert_eq!(verified.positions(), positions(&expected["firstVisible"]));
}

#[test]
fn v2_viewer_sees_the_whole_bucket_and_only_the_delivered_position() {
    let expected = expected();
    let case = case_v2();
    assert_eq!(case.format_version(), 2);
    // El visor ve el cubo entero: no sabe cuántas posiciones son mensajes.
    assert_eq!(case.visible_lines().len(), 16);
    assert_eq!(revealed(&case), positions(&expected["firstVisible"]));
    assert!(
        matches!(&case.visible_lines()[4], VisibleLine::Revealed { alias, text, .. } if alias == "B" && text == "Si haces eso, no vuelvas mañana.")
    );
}

#[test]
fn v2_grant_without_a_pending_request_is_rejected() {
    // Sin petición pendiente la ampliación no entra.
    let mut case = case_v2();
    assert_eq!(case.incorporate(GRANT_V2), Err(Error::RequestMismatch));
}

#[test]
fn v2_grant_of_a_pending_request_reveals_the_expected_positions() {
    let expected = expected();
    let mut case = case_v2_awaiting_grant();
    assert_eq!(case.incorporate(GRANT_V2), Ok(ImportResult::Applied));
    assert_eq!(revealed(&case), positions(&expected["afterGrantVisible"]));
    assert!(
        matches!(&case.visible_lines()[3], VisibleLine::Revealed { alias, text, .. } if alias == "A" && text == "Voy a denunciar el vertido.")
    );
}

#[test]
fn v2_exact_duplicates_of_applied_deliveries_change_nothing() {
    let mut case = case_v2_after_grant();
    let before = case.snapshot().unwrap();
    assert_eq!(case.incorporate(GRANT_V2), Ok(ImportResult::AlreadyApplied));
    assert_eq!(
        case.incorporate(INITIAL_V2),
        Ok(ImportResult::AlreadyApplied)
    );
    assert_eq!(*case.snapshot().unwrap(), *before);
}

#[test]
fn v2_filler_position_can_be_requested_like_any_gap() {
    let expected = expected();
    let mut case = case_v2_after_grant();
    // Una posición de relleno se puede pedir como cualquier hueco.
    let filler = read_document(Document::Envelope, FILLER_V2).unwrap();
    let filler = position(&filler["slot"]);
    assert_eq!(u64::from(filler), expected["fillerRequested"]);
    assert!(case.make_request(filler, &mut TestEntropy).is_ok());
}

// Los expedientes v1 y v2 no se mezclan en ningún sentido: una ampliación
// ajena no supera la firma y otra inicial es otro recibo.

#[test]
fn v2_case_rejects_v1_deliveries_without_changing_the_view() {
    let mut case = case_v2_after_grant();
    let before = case.visible_lines();
    assert_eq!(case.incorporate(GRANT), Err(Error::Signature));
    assert_eq!(case.incorporate(INITIAL), Err(Error::ReceiptConflict));
    assert!(case.visible_lines() == before);
}

#[test]
fn v1_case_rejects_v2_deliveries() {
    let mut first = self::case();
    assert_eq!(first.incorporate(GRANT_V2), Err(Error::Signature));
    assert_eq!(first.incorporate(INITIAL_V2), Err(Error::ReceiptConflict));
}

#[test]
fn v2_grant_alone_asks_for_the_initial_delivery() {
    assert!(matches!(
        verify_initial(GRANT_V2),
        Err(Error::UnknownReceipt)
    ));
}
