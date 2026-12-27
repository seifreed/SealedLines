//! Entregas del formato v1: primera entrega, ampliación, duplicados, contexto y cotejo.
use super::*;

#[test]
fn v02_first_delivery_shows_only_position_three_and_is_not_compared() {
    let verified = verify_initial(INITIAL).unwrap();
    assert_eq!(verified.positions(), vec![3]);
    let case = ViewerCase::open(verified);
    assert_eq!(case.comparison(), Comparison::Pending);
    assert!(matches!(
        case.visible_lines()[0],
        VisibleLine::Private { position: 1 }
    ));
    assert!(matches!(
        case.visible_lines()[1],
        VisibleLine::Private { position: 2 }
    ));
    assert!(
        matches!(&case.visible_lines()[2], VisibleLine::Revealed { alias, text, .. } if alias == "B" && text == "Si haces eso, no vuelvas mañana.")
    );
}

#[test]
fn v05_grant_of_a_pending_request_reveals_its_position_and_no_other() {
    let mut case = case_awaiting_grant();
    assert_eq!(case.incorporate(GRANT), Ok(ImportResult::Applied));
    assert!(
        matches!(&case.visible_lines()[1], VisibleLine::Revealed { position: 2, alias, text } if alias == "A" && text == "Voy a denunciar el vertido.")
    );
    assert!(matches!(
        case.visible_lines()[0],
        VisibleLine::Private { .. }
    ));
}

#[test]
fn v10_exact_duplicates_of_applied_deliveries_change_nothing() {
    let mut case = case_awaiting_grant();
    case.incorporate(GRANT).unwrap();
    let before = case.snapshot().unwrap();
    assert_eq!(case.incorporate(GRANT), Ok(ImportResult::AlreadyApplied));
    assert_eq!(case.incorporate(INITIAL), Ok(ImportResult::AlreadyApplied));
    assert_eq!(*case.snapshot().unwrap(), *before);
}

#[test]
fn v06_grant_alone_in_an_empty_viewer_asks_for_the_initial_delivery() {
    assert!(matches!(verify_initial(GRANT), Err(Error::UnknownReceipt)));
}

#[test]
fn v06_grant_nobody_requested_is_rejected_without_changing_the_view() {
    let mut case = case();
    let before = case.visible_lines();
    assert_eq!(case.incorporate(GRANT), Err(Error::RequestMismatch));
    assert!(case.visible_lines() == before);
}

#[test]
fn v07_delivery_of_another_receipt_is_a_conflict_without_changing_the_view() {
    let mut case = case();
    let before = case.visible_lines();
    assert_eq!(case.incorporate(OTHER), Err(Error::ReceiptConflict));
    assert!(case.visible_lines() == before);
}

#[test]
fn v04_wrong_reference_suspends_incorporating_deliveries() {
    let mut case = case();
    assert_eq!(
        case.compare_receipt("otra referencia"),
        Comparison::Mismatch
    );
    assert_eq!(case.incorporate(GRANT), Err(Error::CompareMismatch));
}

#[test]
fn v04_right_reference_after_a_wrong_one_leaves_the_case_matched() {
    let mut case = case();
    assert_eq!(
        case.compare_receipt("otra referencia"),
        Comparison::Mismatch
    );
    let own = case.receipt_id().to_owned();
    assert_eq!(case.compare_receipt(&own), Comparison::Matched);
    assert_eq!(case.comparison(), Comparison::Matched);
}

#[test]
fn v07_second_receipt_opens_an_independent_case() {
    let case = case();
    let independent = ViewerCase::open(verify_initial(OTHER).unwrap());
    assert_ne!(independent.receipt_id(), case.receipt_id());
}

#[test]
fn v08_delivery_modified_after_signing_never_changes_the_view() {
    let mut case = case();
    let before = case.visible_lines();
    assert_eq!(case.incorporate(&tampered()), Err(Error::Signature));
    assert!(case.visible_lines() == before);
}

/// La referencia se dicta o se pega: los espacios de alrededor no son parte
/// de ella. La regla es del expediente, igual para quien lo use.
#[test]
fn comparison_ignores_the_blanks_around_the_dictated_reference() {
    let mut case = case();
    let pasted = format!("  {}\n", case.receipt_id());
    assert_eq!(case.compare_receipt(&pasted), Comparison::Matched);
}

/// El efecto de incorporar una entrega sale en el registro con palabras fijas.
#[test]
fn import_results_have_fixed_names_for_the_log() {
    assert_eq!(
        [ImportResult::Applied, ImportResult::AlreadyApplied].map(ImportResult::token),
        ["applied", "already_applied"]
    );
}

/// Cada cotejo es un cambio guardable del expediente, coincida o no: sin
/// él, el almacén no sabría que hay algo nuevo que guardar.
#[test]
fn every_comparison_is_a_savable_change_of_the_case() {
    let mut case = case();
    assert_eq!(case.revision(), 0);
    case.compare_receipt("otra referencia");
    assert_eq!(case.revision(), 1);
    let own = case.receipt_id().to_owned();
    case.compare_receipt(&own);
    assert_eq!(case.revision(), 2);
}

/// Pedir, cancelar y reactivar una petición son cambios guardables; repetir
/// una petición que ya existe no cambia nada.
#[test]
fn every_change_of_a_request_is_a_savable_change_of_the_case() {
    use crate::test_support::TestEntropy;
    let mut case = case();
    case.make_request(2, &mut TestEntropy).unwrap();
    assert_eq!(case.revision(), 1);
    case.make_request(2, &mut TestEntropy).unwrap();
    assert_eq!(case.revision(), 1);
    case.cancel_request(2).unwrap();
    assert_eq!(case.revision(), 2);
    case.reactivate_request(2).unwrap();
    assert_eq!(case.revision(), 3);
}
