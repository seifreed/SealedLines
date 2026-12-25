//! Lo que el lector puede hacer coincide con lo que hace cada operación.
use super::*;
use crate::RequestState::{Cancelled, Pending, Satisfied};
use crate::test_support::TestEntropy;

/// Lo que dice cada comprobación coincide con lo que hace su acción, en
/// todas las posiciones, dentro y fuera del tramo. Devuelve cuántas acciones
/// de cada clase se aceptarían.
fn checks_agree_with_actions(viewer: &ViewerCase) -> [usize; 3] {
    let mut accepted = [0; 3];
    let last = u16::try_from(viewer.visible_lines().len()).unwrap();
    for position in 0..=last + 1 {
        let outcomes = [
            (
                viewer.check_request(position),
                viewer
                    .clone()
                    .make_request(position, &mut TestEntropy)
                    .map(|_| ()),
            ),
            (
                viewer.check_cancel(position),
                viewer.clone().cancel_request(position),
            ),
            (
                viewer.check_reactivate(position),
                viewer.clone().reactivate_request(position),
            ),
        ];
        for (index, (check, action)) in outcomes.into_iter().enumerate() {
            assert_eq!(check, action, "posición {position}, acción {index}");
            accepted[index] += usize::from(check.is_ok());
        }
    }
    accepted
}

/// Fuente de cuatro mensajes y lector con el 3 a la vista y ninguna petición.
fn without_requests() -> (SourceCase, ViewerCase) {
    let (source, viewer, _) = delivered(4, &[3]);
    (source, viewer)
}

/// El mismo lector con el 2 y el 4 pendientes y el 1 cancelado. Devuelve
/// también la petición del 2.
fn with_pending_and_cancelled() -> (SourceCase, ViewerCase, Vec<u8>) {
    let (source, mut viewer) = without_requests();
    let request = viewer.make_request(2, &mut TestEntropy).unwrap();
    viewer.make_request(1, &mut TestEntropy).unwrap();
    viewer.cancel_request(1).unwrap();
    viewer.make_request(4, &mut TestEntropy).unwrap();
    (source, viewer, request)
}

/// El mismo lector con la ampliación del 2 ya incorporada.
fn with_a_satisfied_request() -> ViewerCase {
    let (mut source, mut viewer, request) = with_pending_and_cancelled();
    let grant = grant_of(&mut source, &request, APPROVE);
    viewer.incorporate(&grant).unwrap();
    viewer
}

/// El mismo lector tras cotejar una referencia que no coincide.
fn with_a_compare_mismatch() -> ViewerCase {
    let mut viewer = with_a_satisfied_request();
    assert_eq!(viewer.compare_receipt("otro"), crate::Comparison::Mismatch);
    viewer
}

#[test]
fn projection_without_requests_only_the_private_positions_can_be_requested() {
    let (_, viewer) = without_requests();
    // Sin peticiones: se pueden pedir las tres privadas y nada más.
    assert!(viewer.can_exchange());
    assert_eq!(checks_agree_with_actions(&viewer), [3, 0, 0]);
}

#[test]
fn projection_position_check_rejects_outside_and_exposed_positions() {
    let (_, viewer) = without_requests();
    assert_eq!(viewer.check_position(0), Err(Error::Profile));
    assert_eq!(viewer.check_position(5), Err(Error::Profile));
    assert_eq!(viewer.check_position(3), Err(Error::AlreadyExposed));
    assert_eq!(viewer.check_position(2), Ok(()));
}

#[test]
fn projection_pending_and_cancelled_requests_decide_what_each_action_accepts() {
    // Dos pendientes y una cancelada.
    let (_, viewer, _) = with_pending_and_cancelled();
    assert_eq!(
        viewer.request_states(),
        [(1, Cancelled), (2, Pending), (4, Pending)]
    );
    assert_eq!(checks_agree_with_actions(&viewer), [2, 2, 1]);
}

#[test]
fn projection_incorporated_grant_leaves_its_request_satisfied() {
    let (mut source, mut viewer, request) = with_pending_and_cancelled();
    let preview = source.preview_request_now(&request).unwrap();
    let grant = source.decide_now(preview, APPROVE).unwrap().unwrap();
    assert_eq!(viewer.incorporate(&grant), Ok(ImportResult::Applied));
    assert_eq!(
        viewer.request_states(),
        [(1, Cancelled), (2, Satisfied), (4, Pending)]
    );
}

#[test]
fn projection_satisfied_request_is_neither_cancelled_nor_reactivated() {
    let viewer = with_a_satisfied_request();
    // Una satisfecha ni se cancela ni se reactiva; una pendiente no se reactiva.
    assert_eq!(viewer.check_cancel(2), Err(Error::RequestMismatch));
    assert_eq!(viewer.check_reactivate(2), Err(Error::AlreadyExposed));
    assert_eq!(viewer.check_reactivate(4), Err(Error::RequestMismatch));
    assert_eq!(viewer.check_cancel(1), Err(Error::RequestMismatch));
    assert_eq!(checks_agree_with_actions(&viewer), [1, 1, 1]);
}

#[test]
fn projection_compare_mismatch_leaves_only_cancelling() {
    let mut viewer = with_a_satisfied_request();
    // Con discrepancia en el cotejo solo queda cancelar.
    assert_eq!(viewer.compare_receipt("otro"), crate::Comparison::Mismatch);
    assert!(!viewer.can_exchange());
    assert_eq!(viewer.check_request(4), Err(Error::CompareMismatch));
    assert_eq!(viewer.check_reactivate(1), Err(Error::CompareMismatch));
    assert_eq!(checks_agree_with_actions(&viewer), [0, 1, 0]);
}

#[test]
fn projection_matching_reference_restores_the_exchange() {
    let mut viewer = with_a_compare_mismatch();
    let id = viewer.receipt_id().to_owned();
    assert_eq!(viewer.compare_receipt(&id), crate::Comparison::Matched);
    assert!(viewer.can_exchange());
    assert_eq!(checks_agree_with_actions(&viewer), [1, 1, 1]);
}

/// Lector con un recibo de cuatro posiciones y las de `revealed` a la vista.
fn viewer_with(revealed: &[u16]) -> ViewerCase {
    let mut source = source(4);
    let preview = source.preview_initial_now(revealed).unwrap();
    let initial = source.decide_now(preview, APPROVE).unwrap().unwrap();
    ViewerCase::open(verify_initial(&initial).unwrap())
}

/// La primera línea del recibo no tiene anterior; las demás la tienen, y se
/// puede pedir mientras siga privada.
#[test]
fn permissions_previous_is_the_position_just_before_in_the_receipt() {
    use crate::{Previous, PreviousStatus};
    let permissions = viewer_with(&[1, 3]).permissions();
    assert_eq!(permissions.requestable, [2, 4]);
    assert_eq!(
        permissions.previous,
        [
            Previous {
                position: 1,
                status: PreviousStatus::Start,
                request: None,
            },
            Previous {
                position: 3,
                status: PreviousStatus::Eligible,
                request: Some(2),
            },
        ]
    );
}

/// La segunda línea ya tiene anterior: la primera.
#[test]
fn permissions_previous_of_the_second_position_is_the_first() {
    use crate::{Previous, PreviousStatus};
    assert_eq!(
        viewer_with(&[2]).permissions().previous,
        [Previous {
            position: 2,
            status: PreviousStatus::Eligible,
            request: Some(1),
        }]
    );
}

#[test]
fn permissions_previous_already_visible_has_nothing_to_request() {
    use crate::PreviousStatus;
    // Con la anterior ya a la vista no hay nada que pedir.
    let previous = viewer_with(&[2, 3]).permissions().previous;
    assert_eq!(previous[1].status, PreviousStatus::Visible);
    assert_eq!(previous[1].request, None);
}

/// Lector con el 3 a la vista, el 2 pendiente y el 1 cancelado.
fn viewer_with_requests() -> ViewerCase {
    let mut viewer = viewer_with(&[3]);
    viewer.make_request(2, &mut TestEntropy).unwrap();
    viewer.make_request(1, &mut TestEntropy).unwrap();
    viewer.cancel_request(1).unwrap();
    viewer
}

/// Las listas de permisos dicen lo mismo que la comprobación de cada acción.
#[test]
fn permissions_follow_the_checks_of_each_action() {
    let viewer = viewer_with_requests();
    let permissions = viewer.permissions();
    assert_eq!(permissions.requestable, [2, 4]);
    assert_eq!(permissions.cancellable, [2]);
    assert_eq!(permissions.reactivable, [1]);
    for position in 0..=5 {
        let listed = |positions: &[u16]| positions.contains(&position);
        assert_eq!(
            listed(&permissions.requestable),
            viewer.check_request(position).is_ok() && position != 3
        );
        assert_eq!(
            listed(&permissions.cancellable),
            viewer.check_cancel(position).is_ok()
        );
        assert_eq!(
            listed(&permissions.reactivable),
            viewer.check_reactivate(position).is_ok()
        );
    }
}

/// Con el cotejo en discrepancia la anterior sigue existiendo, pero nada se
/// puede pedir: lo dice la misma comprobación que usa la petición.
#[test]
fn permissions_with_a_compare_mismatch_only_allow_cancelling() {
    use crate::PreviousStatus;
    let mut viewer = viewer_with_requests();
    assert_eq!(
        viewer.compare_receipt("otra referencia"),
        crate::Comparison::Mismatch
    );
    let blocked = viewer.permissions();
    assert!(blocked.requestable.is_empty() && blocked.reactivable.is_empty());
    assert_eq!(blocked.cancellable, [2]);
    assert_eq!(blocked.previous[0].status, PreviousStatus::Eligible);
    assert_eq!(blocked.previous[0].request, None);
}
