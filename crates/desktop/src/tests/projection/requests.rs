//! Lo que el expediente ofrece hacer es lo que el núcleo acepta.
use super::*;

/// Vuelve a abrir el expediente: la proyección del estado guardado.
fn reopened(desk: &mut Desk, id: &str) -> CaseView {
    case_of(desk.run(Action::OpenCase(OpenCase { id: id.into() })))
}

/// Posiciones del recibo y sus dos vecinas de fuera del tramo.
fn every_position(case: &CaseView) -> std::ops::RangeInclusive<u16> {
    0..=u16::try_from(case.lines.len()).unwrap() + 1
}

/// Recorre todas las posiciones y comprueba que pedir, cancelar y reactivar
/// se aceptan justo donde la proyección lo anuncia. Devuelve cuántas
/// acciones de cada clase se aceptaron.
fn permissions_are_the_decision(desk: &mut Desk, id: &str) -> [usize; 3] {
    let mut count = [0; 3];
    let positions = every_position(&reopened(desk, id));
    for position in positions.clone() {
        let case = reopened(desk, id);
        let allowed = case.requestable.contains(&position);
        let (codes, file) = (true, None);
        assert_eq!(
            accepted(
                desk,
                Action::Request(Request {
                    position,
                    codes,
                    file
                })
            ),
            allowed,
            "pedir {position}"
        );
        count[0] += usize::from(allowed);
    }
    for position in positions.clone() {
        let case = reopened(desk, id);
        let allowed = cancellable(&case).contains(&position);
        assert_eq!(
            accepted(desk, Action::CancelRequest(CancelRequest { position })),
            allowed,
            "cancelar {position}"
        );
        count[1] += usize::from(allowed);
    }
    for position in positions {
        let case = reopened(desk, id);
        let allowed = reactivable(&case).contains(&position);
        assert_eq!(
            accepted(
                desk,
                Action::ReactivateRequest(ReactivateRequest { position })
            ),
            allowed,
            "reactivar {position}"
        );
        count[2] += usize::from(allowed);
    }
    count
}

/// «Pedir el anterior»: el estado describe la posición anterior y `request`
/// solo está cuando el núcleo aceptaría la petición.
fn previous_mirrors_what_the_core_permits(desk: &mut Desk, id: &str) {
    let case = reopened(desk, id);
    let revealed = |position: u16| {
        case.lines.iter().any(
            |line| matches!(line, Line::Revealed { position: shown, .. } if *shown == position),
        )
    };
    assert_eq!(
        case.previous.len(),
        case.lines
            .iter()
            .filter(|line| matches!(line, Line::Revealed { .. }))
            .count()
    );
    for option in case.previous {
        let target = option.position - 1;
        let expected = if target == 0 {
            PreviousStatus::Start
        } else if revealed(target) {
            PreviousStatus::Visible
        } else {
            PreviousStatus::Eligible
        };
        assert_eq!(option.status, expected, "anterior de {}", option.position);
        assert!(option.request.is_none_or(|position| position == target));
        let action = Action::Request(Request {
            position: target,
            codes: true,
            file: None,
        });
        assert_eq!(
            accepted(desk, action),
            option.request.is_some(),
            "anterior de {}",
            option.position
        );
        reopened(desk, id);
    }
}

/// Abrir un intercambio y leer códigos se aceptan solo si `can_exchange`.
fn exchange_mirrors_what_the_core_permits(desk: &mut Desk, id: &str) -> bool {
    let allowed = reopened(desk, id).can_exchange;
    // Sin archivo elegido: lo que se comprueba es si llega a abrir el diálogo.
    assert_eq!(accepted(desk, pick_exchange()), allowed);
    reopened(desk, id);
    assert_eq!(accepted(desk, Action::ScanStart {}), allowed);
    reopened(desk, id);
    allowed
}

/// Las salidas del lector son peticiones; mostrarlas dice lo mismo.
fn outputs_are_requests(desk: &mut Desk, case: CaseView) {
    assert_eq!(case.operations.len(), 1);
    for output in case.operations {
        assert_eq!(output.kind, OperationKind::Request);
        let operation = output.name;
        let ticket = preview_id(desk.run(Action::Retry(Retry { operation })));
        let shown = desk.run(Action::Commit(Commit {
            preview_id: ticket,
            confirm_all: false,
            codes: true,
            file: None,
        }));
        frames_of(shown, OperationKind::Request);
    }
}

/// Lector con una petición pendiente y su expediente abierto. Devuelve el
/// recibo, la posición pedida y el expediente.
fn pending() -> (Desk, String, u16, CaseView) {
    let (mut desk, requested) = Desk::with_request();
    let id = requested.receipt_id;
    desk.unlock(DesktopMode::Viewer);
    let case = reopened(&mut desk, &id);
    (desk, id, requested.requested, case)
}

#[test]
fn projection_of_a_pending_request_offers_to_cancel_it() {
    let (_desk, _, asked, case) = pending();
    let private = case.lines.len() - 1;
    assert_eq!(request_states(&case), [(asked, RequestState::Pending)]);
    assert_eq!(case.requestable.len(), private);
    assert_eq!(
        (cancellable(&case), reactivable(&case)),
        (vec![asked], Vec::new())
    );
}

#[test]
fn projection_of_the_viewer_outputs_names_them_requests() {
    let (mut desk, _, _, case) = pending();
    outputs_are_requests(&mut desk, case);
}

#[test]
fn projection_with_a_pending_request_allows_exchanges() {
    let (mut desk, id, _, _) = pending();
    assert!(exchange_mirrors_what_the_core_permits(&mut desk, &id));
}

#[test]
fn projection_of_the_previous_message_mirrors_what_the_core_permits_with_a_pending_request() {
    let (mut desk, id, _, _) = pending();
    previous_mirrors_what_the_core_permits(&mut desk, &id);
}

/// Se piden todas las privadas, se cancelan todas y se reactivan todas.
#[test]
fn projection_of_a_pending_request_mirrors_what_the_core_permits() {
    let (mut desk, id, _, case) = pending();
    let private = case.lines.len() - 1;
    assert_eq!(
        permissions_are_the_decision(&mut desk, &id),
        [private, private, private]
    );
}

/// Fuente con la ampliación concedida y su expediente abierto.
fn source_after_granting() -> (Desk, CaseView) {
    let (mut desk, granted) = Desk::with_grant();
    desk.unlock(DesktopMode::Source);
    let source = reopened(&mut desk, &granted.receipt_id);
    (desk, source)
}

#[test]
fn projection_of_the_source_offers_no_requests() {
    let (_desk, source) = source_after_granting();
    assert!(source.can_exchange && source.requestable.is_empty() && source.previous.is_empty());
}

/// La entrega inicial lleva su nombre y lo demás amplía.
#[test]
fn projection_of_the_source_names_each_output() {
    let (_desk, source) = source_after_granting();
    assert_eq!(source.operations.len(), 2);
    for output in &source.operations {
        let expected = if output.name == "initial" {
            OperationKind::Initial
        } else {
            OperationKind::Grant
        };
        assert_eq!(output.kind, expected);
    }
}

#[test]
fn projection_of_the_source_allows_exchanges() {
    let (mut desk, source) = source_after_granting();
    assert!(exchange_mirrors_what_the_core_permits(
        &mut desk,
        &source.receipt_id
    ));
}

/// Lector con la petición ya satisfecha y su expediente abierto. Devuelve el
/// recibo, la posición pedida, la primera del tramo y el expediente.
fn satisfied() -> (Desk, String, u16, u16, CaseView) {
    let (mut desk, accepted) = Desk::with_accepted_grant();
    let id = accepted.receipt_id;
    desk.unlock(DesktopMode::Viewer);
    let case = reopened(&mut desk, &id);
    (desk, id, accepted.requested, accepted.first, case)
}

/// Una satisfecha ni se cancela ni se reactiva.
#[test]
fn projection_of_a_satisfied_request_offers_neither_to_cancel_nor_to_reactivate() {
    let (_desk, _, asked, _, case) = satisfied();
    assert!(request_states(&case).contains(&(asked, RequestState::Satisfied)));
    assert!(!cancellable(&case).contains(&asked) && !reactivable(&case).contains(&asked));
}

/// El 02 ya está a la vista: la anterior privada es el 01, y se pide.
#[test]
fn projection_of_the_previous_message_mirrors_what_the_core_permits_with_a_satisfied_request() {
    let (mut desk, id, _, _, _) = satisfied();
    previous_mirrors_what_the_core_permits(&mut desk, &id);
    assert_eq!(reopened(&mut desk, &id).requests.len(), 2);
}

/// Una cancelada no se pide; una satisfecha ni se cancela ni se reactiva.
#[test]
fn projection_of_satisfied_and_cancelled_requests_mirrors_what_the_core_permits() {
    let (mut desk, id, _, first, case) = satisfied();
    let private = case.lines.len() - 2;
    previous_mirrors_what_the_core_permits(&mut desk, &id);
    desk.run(Action::CancelRequest(CancelRequest { position: first }));
    assert_eq!(
        permissions_are_the_decision(&mut desk, &id),
        [private - 1, private - 1, private]
    );
}

/// Lector con una petición pendiente que coteja un recibo que no es el suyo.
/// Devuelve el recibo, las posiciones privadas que tenía y la vista del cotejo.
fn mismatched() -> (Desk, String, usize, View) {
    let (mut desk, requested) = Desk::with_request();
    let id = requested.receipt_id;
    desk.unlock(DesktopMode::Viewer);
    let private = reopened(&mut desk, &id).lines.len() - 1;
    let view = desk.attempt(Action::Compare(Compare { id: "otro".into() }));
    (desk, id, private, view)
}

#[test]
fn projection_with_a_mismatched_receipt_reports_the_mismatch() {
    let (_desk, _, _, view) = mismatched();
    assert_eq!(view.error_code, Some("PROTO_COMPARE_MISMATCH"));
    let case = case_of(view);
    assert_eq!(case.comparison, Some(Comparison::Mismatch));
}

#[test]
fn projection_with_a_mismatched_receipt_offers_no_request_and_no_exchange() {
    let (_desk, _, _, view) = mismatched();
    let case = case_of(view);
    assert!(!case.can_exchange && case.requestable.is_empty() && reactivable(&case).is_empty());
    assert!(case.previous.iter().all(|option| option.request.is_none()));
}

#[test]
fn projection_with_a_mismatched_receipt_refuses_exchanges() {
    let (mut desk, id, _, _) = mismatched();
    assert!(!exchange_mirrors_what_the_core_permits(&mut desk, &id));
}

#[test]
fn projection_of_the_previous_message_mirrors_what_the_core_permits_with_a_mismatched_receipt() {
    let (mut desk, id, _, _) = mismatched();
    previous_mirrors_what_the_core_permits(&mut desk, &id);
}

/// Solo queda cancelar la petición pendiente.
#[test]
fn projection_with_a_mismatched_receipt_only_offers_to_cancel() {
    let (mut desk, id, _, _) = mismatched();
    assert_eq!(permissions_are_the_decision(&mut desk, &id), [0, 1, 0]);
}

/// Con el recibo cotejado vuelve todo lo demás.
#[test]
fn projection_with_the_receipt_matched_again_offers_everything_back() {
    let (mut desk, id, private, _) = mismatched();
    // La petición pendiente se cancela mientras el recibo no coincide.
    assert_eq!(permissions_are_the_decision(&mut desk, &id), [0, 1, 0]);
    let case = case_of(desk.run(Action::Compare(Compare { id: id.clone() })));
    assert_eq!(case.comparison, Some(Comparison::Matched));
    assert!(exchange_mirrors_what_the_core_permits(&mut desk, &id));
    assert_eq!(reopened(&mut desk, &id).requestable.len(), private - 1);
}
