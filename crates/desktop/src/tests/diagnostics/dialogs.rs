//! Un diálogo de guardar cancelado no crea ni decide nada.
use super::*;

/// La fuente abre la petición y la aprueba; el diálogo de guardar devuelve
/// lo que la prueba dejó elegido, o se cancela.
fn approve(desk: &mut Desk, request: PathBuf) -> (View, Vec<Value>) {
    desk.offer(request);
    let ticket = preview_id(desk.run(Action::ChooseExchange {}));
    capture(|| {
        desk.attempt(Action::Decide(Decide {
            preview_id: ticket,
            approve: true,
            confirm_all: false,
            codes: false,
        }))
    })
}

/// Lector: guardar la petición se cancela. No se ha creado nada.
#[test]
fn diag_cancelled_request_dialog_creates_nothing() {
    let (mut desk, requested) = Desk::with_request();
    desk.open(DesktopMode::Viewer, &requested);
    let position = requested.first;
    let (view, events) = capture(|| {
        desk.attempt(Action::Request(Request {
            position,
            codes: false,
        }))
    });
    assert!(view.error.is_none());
    assert!(named(&events, "request.created").is_empty());
    assert_eq!(info_names(&events), ["delivery.export_cancelled"]);
}
/// Fuente: aprobar y cancelar el guardado no es una decisión.
#[test]
fn diag_cancelled_grant_dialog_is_not_a_decision() {
    let (mut desk, requested) = Desk::with_request();
    desk.unlock(DesktopMode::Source);
    let (view, events) = approve(&mut desk, requested.file);
    assert!(view.error.is_none());
    assert!(named(&events, "consent.decided").is_empty());
    assert_eq!(info_names(&events), ["delivery.export_cancelled"]);
}
/// Tras cancelar, ahora sí se aprueba y se escribe la ampliación.
#[test]
fn diag_grant_approved_after_a_cancelled_dialog_is_decided_once() {
    let (mut desk, requested) = Desk::with_request();
    desk.unlock(DesktopMode::Source);
    approve(&mut desk, requested.file.clone());
    let grant = desk.file("grant.slines");
    desk.save_to(grant.clone());
    let (view, events) = approve(&mut desk, requested.file);
    assert!(view.error.is_none());
    assert_eq!(named(&events, "consent.decided").len(), 1);
    assert!(grant.is_file());
}
