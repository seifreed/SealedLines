//! Lo que el lector puede hacer coincide con lo que hace cada operación.
use super::*;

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
                viewer.clone().make_request(position).map(|_| ()),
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

#[test]
fn projection_request_checks_are_the_decision_in_every_state() {
    use crate::RequestState::{Cancelled, Pending, Satisfied};
    let mut source = source(4);
    let preview = source.preview_initial_now(&[3]).unwrap();
    let initial = source.decide_now(preview, APPROVE).unwrap().unwrap();
    let mut viewer = ViewerCase::open(verify_initial(&initial).unwrap()).unwrap();
    // Sin peticiones: se pueden pedir las tres privadas y nada más.
    assert!(viewer.can_exchange());
    assert_eq!(checks_agree_with_actions(&viewer), [3, 0, 0]);
    assert_eq!(viewer.check_position(0), Err(Error::Profile));
    assert_eq!(viewer.check_position(5), Err(Error::Profile));
    assert_eq!(viewer.check_position(3), Err(Error::AlreadyExposed));
    assert_eq!(viewer.check_position(2), Ok(()));
    // Una pendiente, una cancelada y una satisfecha.
    let request = viewer.make_request(2).unwrap();
    viewer.make_request(1).unwrap();
    viewer.cancel_request(1).unwrap();
    viewer.make_request(4).unwrap();
    assert_eq!(
        viewer.request_states(),
        [(1, Cancelled), (2, Pending), (4, Pending)]
    );
    assert_eq!(checks_agree_with_actions(&viewer), [2, 2, 1]);
    let preview = source.preview_request_now(&request).unwrap();
    let grant = source.decide_now(preview, APPROVE).unwrap().unwrap();
    assert_eq!(viewer.incorporate(&grant), Ok(ImportResult::Applied));
    assert_eq!(
        viewer.request_states(),
        [(1, Cancelled), (2, Satisfied), (4, Pending)]
    );
    // Una satisfecha ni se cancela ni se reactiva; una pendiente no se reactiva.
    assert_eq!(viewer.check_cancel(2), Err(Error::RequestMismatch));
    assert_eq!(viewer.check_reactivate(2), Err(Error::AlreadyExposed));
    assert_eq!(viewer.check_reactivate(4), Err(Error::RequestMismatch));
    assert_eq!(viewer.check_cancel(1), Err(Error::RequestMismatch));
    assert_eq!(checks_agree_with_actions(&viewer), [1, 1, 1]);
    // Con discrepancia en el cotejo solo queda cancelar.
    assert_eq!(viewer.compare_receipt("otro"), Err(Error::CompareMismatch));
    assert!(!viewer.can_exchange());
    assert_eq!(viewer.check_request(4), Err(Error::CompareMismatch));
    assert_eq!(viewer.check_reactivate(1), Err(Error::CompareMismatch));
    assert_eq!(checks_agree_with_actions(&viewer), [0, 1, 0]);
    let id = viewer.receipt_id().to_owned();
    viewer.compare_receipt(&id).unwrap();
    assert!(viewer.can_exchange());
    assert_eq!(checks_agree_with_actions(&viewer), [1, 1, 1]);
}

/// Lector con un recibo de cuatro posiciones y las de `revealed` a la vista.
fn viewer_with(revealed: &[u16]) -> ViewerCase {
    let mut source = source(4);
    let preview = source.preview_initial_now(revealed).unwrap();
    let initial = source.decide_now(preview, APPROVE).unwrap().unwrap();
    ViewerCase::open(verify_initial(&initial).unwrap()).unwrap()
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
    // Con la anterior ya a la vista no hay nada que pedir.
    let previous = viewer_with(&[2, 3]).permissions().previous;
    assert_eq!(previous[1].status, PreviousStatus::Visible);
    assert_eq!(previous[1].request, None);
}

/// Con el cotejo en discrepancia la anterior sigue existiendo, pero nada se
/// puede pedir: lo dice la misma comprobación que usa la petición.
#[test]
fn permissions_follow_the_checks_of_each_action() {
    use crate::PreviousStatus;
    let mut viewer = viewer_with(&[3]);
    viewer.make_request(2).unwrap();
    viewer.make_request(1).unwrap();
    viewer.cancel_request(1).unwrap();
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
    viewer.compare_receipt("otra referencia").unwrap_err();
    let blocked = viewer.permissions();
    assert!(blocked.requestable.is_empty() && blocked.reactivable.is_empty());
    assert_eq!(blocked.cancellable, [2]);
    assert_eq!(blocked.previous[0].status, PreviousStatus::Eligible);
    assert_eq!(blocked.previous[0].request, None);
}
