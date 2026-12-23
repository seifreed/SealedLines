//! La fuente muestra una salida como códigos en lugar de escribirla.
use super::*;

/// Sin diálogo ni archivo: la pantalla de códigos no lleva texto y el
/// registro anota los códigos mostrados, no una entrega escrita.
pub(super) fn assert_initial_is_shown_as_codes(view: View, events: &[Value]) -> Vec<Matrix> {
    let json = serde_json::to_string(&view).unwrap();
    assert!(!json.contains("Si haces") && !json.contains("La cita"));
    let initial = frames_of(view, OperationKind::Initial);
    assert!(initial.len() > 1);
    let shown = named(events, "codes.shown");
    assert_eq!(shown.len(), 1);
    assert_eq!(shown[0]["kind"], "initial");
    assert_eq!(shown[0]["count"], initial.len());
    assert!(named(events, "delivery.written").is_empty());
    initial
}
/// El sondeo conserva los códigos en pantalla.
pub(super) fn assert_polling_keeps_the_codes(desk: &mut Desk, initial: &[Matrix]) {
    assert_eq!(
        frames_of(desk.run(Action::Status {}), OperationKind::Initial),
        initial
    );
}
/// Repetir la misma salida por códigos no vuelve a firmar: mismos códigos.
pub(super) fn assert_retry_shows_the_same_codes(desk: &mut Desk, initial: &[Matrix]) {
    let again = retry_initial_as_codes(desk);
    assert_eq!(frames_of(again, OperationKind::Initial), initial);
}

#[test]
fn qr_initial_delivery_as_codes_shows_no_text_and_writes_no_delivery() {
    let mut desk = Desk::memory();
    let (view, events) = show_initial_as_codes(&mut desk);
    assert_initial_is_shown_as_codes(view, &events);
}
#[test]
fn qr_codes_on_screen_survive_the_polling() {
    let mut desk = Desk::memory();
    let (view, _) = show_initial_as_codes(&mut desk);
    let initial = frames_of(view, OperationKind::Initial);
    assert_polling_keeps_the_codes(&mut desk, &initial);
}
#[test]
fn qr_output_shown_as_codes_is_stored_unmarked() {
    let mut desk = Desk::memory();
    let (view, _) = show_initial_as_codes(&mut desk);
    let initial = frames_of(view, OperationKind::Initial);
    assert_closed_codes_leave_the_output_stored(&mut desk, &initial);
}
#[test]
fn qr_retry_of_a_stored_output_shows_the_same_codes() {
    let mut desk = Desk::memory();
    let (view, _) = show_initial_as_codes(&mut desk);
    let initial = frames_of(view, OperationKind::Initial);
    desk.run(Action::CodesDone {});
    assert_retry_shows_the_same_codes(&mut desk, &initial);
}

/// Fuente con un borrador de ocho mensajes largos y su entrega completa a la
/// vista: demasiado para códigos. Devuelve el tique.
fn oversized_ticket(desk: &mut Desk) -> String {
    let texts: Vec<String> = (0..8)
        .map(|number| format!("Texto ficticio {number} ").repeat(400))
        .collect();
    let texts: Vec<&str> = texts.iter().map(String::as_str).collect();
    desk.draft_of(&texts);
    preview_id(desk.run(Action::PreviewInitial(PreviewInitial {
        label: "Ejemplo".into(),
        slots: (1..=8).collect(),
    })))
}
/// Intenta mostrar como códigos la entrega de ese tique.
fn commit_as_codes(desk: &mut Desk, ticket: String) -> (View, Vec<Value>) {
    capture(|| {
        desk.attempt(Action::Commit(Commit {
            preview_id: ticket,
            confirm_all: true,
            codes: true,
        }))
    })
}

#[test]
fn qr_output_too_large_for_codes_is_refused_with_its_limit() {
    let mut desk = Desk::unlocked(DesktopMode::Source);
    let ticket = oversized_ticket(&mut desk);
    let (view, events) = commit_as_codes(&mut desk, ticket);
    assert_eq!(view.error, Some(Refusal::CodesTooLarge));
    let refused = named(&events, "codes.rejected");
    assert_eq!(refused.len(), 1);
    assert_eq!(refused[0]["error_code"], "QR_TOO_LARGE");
    assert_eq!(refused[0]["limit"], codes::MAX_TRANSFER);
}
/// Nada se ha reservado ni guardado: sigue sin expedientes.
#[test]
fn qr_output_too_large_for_codes_reserves_nothing() {
    let mut desk = Desk::unlocked(DesktopMode::Source);
    let ticket = oversized_ticket(&mut desk);
    commit_as_codes(&mut desk, ticket);
    assert!(
        probe::store(&mut desk.controller)
            .list_cases(0)
            .unwrap()
            .is_empty()
    );
}
