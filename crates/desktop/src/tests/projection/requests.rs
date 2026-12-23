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
        let codes = true;
        assert_eq!(
            accepted(desk, Action::Request(Request { position, codes })),
            allowed,
            "pedir {position}"
        );
        count[0] += usize::from(allowed);
    }
    for position in positions.clone() {
        let case = reopened(desk, id);
        let allowed = case.cancellable.contains(&position);
        assert_eq!(
            accepted(desk, Action::CancelRequest(CancelRequest { position })),
            allowed,
            "cancelar {position}"
        );
        count[1] += usize::from(allowed);
    }
    for position in positions {
        let case = reopened(desk, id);
        let allowed = case.reactivable.contains(&position);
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
fn previous_is_the_decision(desk: &mut Desk, id: &str) {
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
fn exchange_is_the_decision(desk: &mut Desk, id: &str) -> bool {
    let allowed = reopened(desk, id).can_exchange;
    // Sin archivo elegido: lo que se comprueba es si llega a abrir el diálogo.
    assert_eq!(accepted(desk, Action::ChooseExchange {}), allowed);
    reopened(desk, id);
    assert_eq!(accepted(desk, Action::ScanStart {}), allowed);
    reopened(desk, id);
    allowed
}

/// Las salidas del lector son peticiones; mostrarlas dice lo mismo.
fn outputs_are_requests(desk: &mut Desk, case: CaseView) {
    assert_eq!(case.operation_kinds.len(), 1);
    for (operation, _) in case.operations {
        assert_eq!(case.operation_kinds[&operation], OperationKind::Request);
        let ticket = preview_id(desk.run(Action::Retry(Retry { operation })));
        let shown = desk.run(Action::Commit(Commit {
            preview_id: ticket,
            confirm_all: false,
            codes: true,
        }));
        frames_of(shown, OperationKind::Request);
    }
}

#[test]
fn projection_of_a_pending_request_is_the_decision() {
    let (mut desk, requested) = Desk::with_request();
    let id = requested.receipt_id;
    desk.unlock(DesktopMode::Viewer);
    let case = reopened(&mut desk, &id);
    let private = case.lines.len() - 1;
    let asked = requested.requested;
    assert_eq!(case.requests, [(asked, RequestState::Pending)]);
    assert_eq!(case.requestable.len(), private);
    assert_eq!(
        (&case.cancellable[..], &case.reactivable[..]),
        (&[asked][..], &[][..])
    );
    outputs_are_requests(&mut desk, case);
    assert!(exchange_is_the_decision(&mut desk, &id));
    previous_is_the_decision(&mut desk, &id);
    // Se piden todas las privadas, se cancelan todas y se reactivan todas.
    assert_eq!(
        permissions_are_the_decision(&mut desk, &id),
        [private, private, private]
    );
}

#[test]
fn projection_of_the_source_names_each_output_and_offers_no_requests() {
    let (mut desk, granted) = Desk::with_grant();
    desk.unlock(DesktopMode::Source);
    let source = reopened(&mut desk, &granted.receipt_id);
    assert!(source.can_exchange && source.requestable.is_empty() && source.previous.is_empty());
    // La entrega inicial lleva su nombre y lo demás amplía.
    assert_eq!(source.operations.len(), 2);
    assert_eq!(source.operation_kinds.len(), source.operations.len());
    for (operation, _) in &source.operations {
        let expected = if operation == "initial" {
            OperationKind::Initial
        } else {
            OperationKind::Grant
        };
        assert_eq!(source.operation_kinds[operation], expected);
    }
    assert!(exchange_is_the_decision(&mut desk, &source.receipt_id));
}

#[test]
fn projection_of_satisfied_and_cancelled_requests_is_the_decision() {
    let (mut desk, accepted) = Desk::with_accepted_grant();
    let id = accepted.receipt_id;
    desk.unlock(DesktopMode::Viewer);
    let case = reopened(&mut desk, &id);
    let private = case.lines.len() - 2;
    let (asked, first) = (accepted.requested, accepted.first);
    assert!(case.requests.contains(&(asked, RequestState::Satisfied)));
    assert!(!case.cancellable.contains(&asked) && !case.reactivable.contains(&asked));
    previous_is_the_decision(&mut desk, &id);
    // El 02 ya está a la vista: la anterior privada es el 01. Se pide y se cancela.
    assert_eq!(reopened(&mut desk, &id).requests.len(), 2);
    desk.run(Action::CancelRequest(CancelRequest { position: first }));
    // Una cancelada no se pide; una satisfecha ni se cancela ni se reactiva.
    assert_eq!(
        permissions_are_the_decision(&mut desk, &id),
        [private - 1, private - 1, private]
    );
}

#[test]
fn projection_with_a_mismatched_receipt_only_offers_to_cancel() {
    let (mut desk, requested) = Desk::with_request();
    let id = requested.receipt_id;
    desk.unlock(DesktopMode::Viewer);
    let private = reopened(&mut desk, &id).lines.len() - 1;
    let view = desk.attempt(Action::Compare(Compare { id: "otro".into() }));
    assert_eq!(view.error_code, Some("PROTO_COMPARE_MISMATCH"));
    let case = case_of(view);
    assert_eq!(case.comparison, Some(Comparison::Mismatch));
    assert!(!case.can_exchange && case.requestable.is_empty() && case.reactivable.is_empty());
    assert!(case.previous.iter().all(|option| option.request.is_none()));
    assert!(!exchange_is_the_decision(&mut desk, &id));
    previous_is_the_decision(&mut desk, &id);
    // Solo queda cancelar la petición pendiente.
    assert_eq!(permissions_are_the_decision(&mut desk, &id), [0, 1, 0]);
    // Con el recibo cotejado vuelve todo lo demás.
    let case = case_of(desk.run(Action::Compare(Compare { id: id.clone() })));
    assert_eq!(case.comparison, Some(Comparison::Matched));
    assert!(exchange_is_the_decision(&mut desk, &id));
    assert_eq!(reopened(&mut desk, &id).requestable.len(), private - 1);
}
