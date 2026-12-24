//! La ampliación en manos del lector: abrirla no es incorporarla, y
//! aceptarla o borrar el expediente deja un único INFO.
use super::*;
use stage::Staged;

/// El lector abre su expediente y elige la ampliación. Devuelve los eventos
/// de abrirla.
fn open_grant(desk: &mut Desk, granted: &Staged) -> (View, Vec<Value>) {
    desk.open(DesktopMode::Viewer, granted);
    desk.offer(granted.file.clone());
    capture(|| desk.attempt(Action::ChooseExchange {}))
}

/// Lector: abrir la ampliación la enseña, no la incorpora.
#[test]
fn diag_opened_grant_is_previewed_and_not_incorporated() {
    let (mut desk, granted) = Desk::with_grant();
    let (view, events) = open_grant(&mut desk, &granted);
    assert!(view.error.is_none());
    assert!(named(&events, "delivery.incorporated").is_empty());
    assert!(named(&events, "delivery.accepted").is_empty());
    assert_eq!(level(&events, "delivery.previewed"), ["DEBUG"]);
    assert_eq!(info_names(&events), ["exchange.opened"]);
    assert_eq!(named(&events, "exchange.opened")[0]["kind"], "grant");
    assert!(high(&events).is_empty());
    for event in events.iter().filter(|event| event["level"] == "INFO") {
        let message = event["message"].as_str().unwrap().to_lowercase();
        assert!(!message.contains("incorporad"), "{event}");
    }
}
#[test]
fn diag_discarded_grant_preview_logs_no_incorporation() {
    let (mut desk, granted) = Desk::with_grant();
    open_grant(&mut desk, &granted);
    let (_, events) = capture(|| desk.attempt(Action::Discard {}));
    assert!(named(&events, "delivery.incorporated").is_empty());
    assert!(info_names(&events).is_empty());
}
#[test]
fn diag_discarded_grant_preview_leaves_the_position_private() {
    let (mut desk, granted) = Desk::with_grant();
    open_grant(&mut desk, &granted);
    desk.attempt(Action::Discard {});
    let id = granted.receipt_id.as_str();
    let stored = probe::viewer_store(&mut desk.controller)
        .load_viewer(id)
        .unwrap();
    let asked = sealedlines_protocol::VisibleLine::Private {
        position: granted.requested,
    };
    assert!(stored.visible_lines().contains(&asked));
}

/// Lector sobre SQLCipher real que acepta la ampliación. Devuelve la vista y
/// los eventos de aceptarla.
fn accept_grant_on_disk() -> (Desk, View, Vec<Value>) {
    let (mut desk, granted) = Desk::disk_with_grant();
    desk.open(DesktopMode::Viewer, &granted);
    desk.offer(granted.file);
    let ticket = preview_id(desk.run(Action::ChooseExchange {}));
    let (view, events) = capture(|| {
        desk.attempt(Action::AcceptDelivery(AcceptDelivery {
            preview_id: ticket,
        }))
    });
    (desk, view, events)
}

/// Sobre SQLCipher real: aceptarla de verdad deja un único INFO de entrega
/// aceptada; el almacén no añade ninguno.
#[test]
fn diag_accepted_grant_is_one_info() {
    let (_desk, view, events) = accept_grant_on_disk();
    assert!(view.error.is_none());
    assert_eq!(info_names(&events), ["delivery.accepted"]);
    assert_eq!(named(&events, "delivery.accepted")[0]["result"], "applied");
    assert_eq!(level(&events, "delivery.accept_grant"), ["DEBUG"]);
    assert!(high(&events).is_empty());
}
/// Sobre SQLCipher real: un único INFO, el del almacén, con las filas borradas.
#[test]
fn diag_deleted_case_is_one_info_from_the_store() {
    let (mut desk, _, _) = accept_grant_on_disk();
    let (view, events) = capture(|| desk.attempt(Action::Delete(Delete { confirmed: true })));
    assert!(view.error.is_none());
    assert_eq!(info_names(&events), ["case.delete"]);
    assert_eq!(named(&events, "case.delete")[0]["rows"], 1);
    assert!(named(&events, "case.deleted").is_empty());
}

/// Sin la confirmación expresa no se borra nada, y lo que se dice es que
/// falta confirmar: no es un fallo del almacén.
#[test]
fn diag_unconfirmed_delete_is_a_missing_confirmation_not_a_store_failure() {
    let (mut desk, _, _) = accept_grant_on_disk();
    let (view, events) = capture(|| desk.attempt(Action::Delete(Delete { confirmed: false })));
    assert_eq!(view.error, Some(Refusal::ConfirmDelete));
    assert_eq!(view.error_code, Some("UI_CONFIRMATION"));
    let refused = named(&events, "case.delete_refused");
    assert_eq!(refused[0]["error_code"], "UI_CONFIRMATION");
    assert!(named(&events, "case.delete").is_empty());
}
