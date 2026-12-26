//! Registro de incorporar entregas: rechazos una sola vez y silencio al aplicar.
use super::*;

#[test]
fn log_grant_nobody_requested_is_a_warning_naming_the_request() {
    let mut case = case();
    let (result, events) = capture(|| case.incorporate(GRANT));
    assert_eq!(result, Err(Error::RequestMismatch));
    let event = named(&events, "delivery.rejected")[0];
    assert_eq!(event["level"], "WARN");
    assert_eq!(event["error_code"], "PROTO_REQUEST_MISMATCH");
    assert_eq!(event["reason"], "request");
}

#[test]
fn log_delivery_of_another_receipt_is_one_warning_naming_the_receipt() {
    let mut case = case();
    let (result, events) = capture(|| case.incorporate(OTHER));
    assert_eq!(result, Err(Error::ReceiptConflict));
    let found = named(&events, "delivery.rejected");
    assert_eq!(found.len(), 1);
    assert_eq!(found[0]["level"], "WARN");
    assert_eq!(found[0]["error_code"], "PROTO_RECEIPT_CONFLICT");
    assert_eq!(found[0]["reason"], "receipt");
}

/// Lo que no es un sobre legible, o es una petición, no es una entrega que
/// incorporar: un único aviso con su motivo y nada de la verificación.
#[test]
fn log_what_is_not_a_delivery_is_one_warning_naming_why() {
    for (bytes, reason) in [(b"{}".as_slice(), "envelope"), (REQUEST, "kind")] {
        let mut case = case();
        let (result, events) = capture(|| case.incorporate(bytes));
        assert_eq!(result, Err(Error::Format), "{reason}");
        let found = named(&events, "delivery.rejected");
        assert_eq!(found.len(), 1, "{reason}");
        assert_eq!(found[0]["level"], "WARN");
        assert_eq!(found[0]["error_code"], "PROTO_FORMAT");
        assert_eq!(found[0]["reason"], reason);
        assert!(named(&events, "signature.rejected").is_empty(), "{reason}");
        assert_eq!(case.revision(), 0);
    }
}

/// Una petición no es ninguna clase de entrega.
#[test]
fn request_is_not_a_kind_of_delivery() {
    assert_eq!(DeliveryKind::of(Operation::Request), None);
    assert_eq!(
        DeliveryKind::of(Operation::Initial),
        Some(DeliveryKind::Initial)
    );
    assert_eq!(
        DeliveryKind::of(Operation::Grant),
        Some(DeliveryKind::Grant)
    );
}

#[test]
fn log_tampered_delivery_is_reported_by_the_signature_check_only() {
    let mut case = case();
    let bytes = tampered();
    let (result, events) = capture(|| case.incorporate(&bytes));
    assert_eq!(result, Err(Error::Signature));
    assert_eq!(named(&events, "signature.rejected").len(), 1);
    assert!(
        named(&events, "delivery.rejected").is_empty(),
        "un rechazo se registra una sola vez"
    );
}

/// Incorporar no anuncia nada: lo registra quien sabe si la guarda.
#[test]
fn log_applied_delivery_announces_nothing_above_debug() {
    let mut case = case_awaiting_grant();
    let (result, events) = capture(|| case.incorporate(GRANT));
    assert_eq!(result, Ok(ImportResult::Applied));
    // Una revisión por la petición y otra por la ampliación.
    assert_eq!(case.revision(), 2);
    assert!(named(&events, "delivery.rejected").is_empty());
    assert!(quiet_above_debug(&events));
}

#[test]
fn log_already_applied_delivery_announces_nothing_and_keeps_the_revision() {
    let mut case = case_awaiting_grant();
    case.incorporate(GRANT).unwrap();
    let (result, events) = capture(|| case.incorporate(GRANT));
    assert_eq!(result, Ok(ImportResult::AlreadyApplied));
    assert_eq!(case.revision(), 2);
    assert!(quiet_above_debug(&events));
}

#[test]
fn log_delivery_into_a_blocked_case_names_the_block() {
    let mut blocked = case_awaiting_grant();
    assert_eq!(
        blocked.compare_receipt("otra referencia"),
        Comparison::Mismatch
    );
    let (result, events) = capture(|| blocked.incorporate(GRANT));
    assert_eq!(result, Err(Error::CompareMismatch));
    let event = named(&events, "delivery.rejected")[0];
    assert_eq!(event["error_code"], "PROTO_COMPARE_MISMATCH");
    assert_eq!(event["reason"], "blocked");
    assert!(events.iter().all(|e| e["level"] != "ERROR"));
}

// Una vista previa es la misma incorporación sobre una copia que se
// descarta: deja el mismo estado y, si falla, el mismo aviso.

#[test]
fn log_incorporating_into_a_discardable_copy_is_quiet() {
    let mut candidate = case_awaiting_grant().clone();
    let (result, events) = capture(|| candidate.incorporate(GRANT));
    assert_eq!(result, Ok(ImportResult::Applied));
    assert!(quiet_above_debug(&events));
}

#[test]
fn discardable_copy_and_its_original_reach_the_same_state() {
    let mut stored = case_awaiting_grant();
    let mut candidate = stored.clone();
    candidate.incorporate(GRANT).unwrap();
    assert_eq!(stored.incorporate(GRANT), Ok(ImportResult::Applied));
    assert_eq!(*candidate.snapshot().unwrap(), *stored.snapshot().unwrap());
    assert!(candidate.visible_lines() == stored.visible_lines());
}

#[test]
fn log_rejection_over_a_discardable_copy_is_the_same_warning() {
    // Un rechazo sobre la copia es el mismo aviso que sobre el original.
    let mut original = case();
    let mut copy = original.clone();
    for blocked in [&mut copy, &mut original] {
        let (result, events) = capture(|| blocked.incorporate(GRANT));
        assert_eq!(result, Err(Error::RequestMismatch));
        let rejected = named(&events, "delivery.rejected");
        assert_eq!(rejected.len(), 1);
        assert_eq!(rejected[0]["level"], "WARN");
        assert_eq!(rejected[0]["reason"], "request");
    }
}
