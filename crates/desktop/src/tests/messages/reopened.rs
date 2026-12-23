//! Volver a abrir una entrega inicial ya incorporada dice que no ha cambiado
//! nada, también después de cotejar el recibo: no vuelve a pedir el cotejo.
use super::*;
use stage::Staged;

/// El lector abre el archivo del intercambio preparado y acepta lo que trae.
fn accept_staged(desk: &mut Desk, staged: &Staged) -> View {
    desk.offer(staged.file.clone());
    let ticket = preview_id(desk.run(Action::ChooseExchange {}));
    desk.run(Action::AcceptDelivery(AcceptDelivery {
        preview_id: ticket,
    }))
}
/// Lector con la entrega inicial incorporada y el recibo cotejado, que la
/// abre otra vez. Devuelve la vista y los eventos de esa segunda vez.
fn reopened_after_comparing() -> (View, Vec<Value>) {
    let (mut desk, staged) = Desk::with_initial();
    desk.unlock(DesktopMode::Viewer);
    accept_staged(&mut desk, &staged);
    let id = staged.receipt_id.clone();
    assert!(desk.run(Action::Compare(Compare { id })).error.is_none());
    capture(|| accept_staged(&mut desk, &staged))
}

#[test]
fn notice_of_a_first_initial_delivery_says_it_was_verified() {
    let (mut desk, staged) = Desk::with_initial();
    desk.unlock(DesktopMode::Viewer);
    let first = accept_staged(&mut desk, &staged);
    assert_eq!(first.notice, Some(Notice::DeliveryVerified));
    assert_eq!(case_of(first).new_positions, [staged.delivered]);
}
#[test]
fn notice_of_a_reopened_initial_delivery_says_nothing_changed() {
    let (again, events) = reopened_after_comparing();
    assert_eq!(again.notice, Some(Notice::AlreadyVerified));
    let accepted = named(&events, "delivery.accepted");
    assert_eq!(accepted[0]["result"], "already_applied");
    assert_eq!(accepted[0]["count"], 0);
}
#[test]
fn reopened_initial_delivery_adds_nothing_and_keeps_the_comparison() {
    let (again, _) = reopened_after_comparing();
    let case = case_of(again);
    assert!(case.new_positions.is_empty());
    assert_eq!(case.comparison, Some(Comparison::Matched));
}
