//! Un diálogo de guardar cancelado no crea ni decide nada.
use super::*;

/// La fuente abre la petición y la aprueba; el diálogo de guardar devuelve
/// lo que la prueba dejó elegido, o se cancela.
fn approve(desk: &mut Desk, request: PathBuf) -> (View, Vec<Value>) {
    desk.offer(request);
    let ticket = preview_id(desk.run(pick_exchange()));
    capture(|| {
        desk.attempt(Action::Decide(Decide {
            preview_id: ticket,
            approve: true,
            confirm_all: false,
            codes: false,
            file: None,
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
            file: None,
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

/// Nombre de filtro que solo estas pruebas escriben: si saliera en el
/// registro o en la proyección se reconocería.
const WRITTEN: &str = "Rótulo ficticio del filtro";

/// La fuente pide importar con ese nombre de filtro y cancela el diálogo.
fn import_with_a_written_filter() -> (Desk, View, Vec<Value>) {
    let mut desk = Desk::unlocked(DesktopMode::Source);
    let (view, events) = capture(|| {
        desk.attempt(Action::Import(Import {
            filter: filter(WRITTEN),
        }))
    });
    (desk, view, events)
}

/// El nombre del filtro lo redacta la interfaz en su idioma y llega al
/// diálogo tal cual: el núcleo no escribe ninguno.
#[test]
fn diag_dialog_filter_is_the_one_the_interface_wrote() {
    let (desk, _, _) = import_with_a_written_filter();
    assert_eq!(*desk.dialogs.filters.borrow(), [WRITTEN]);
}
/// Lo mismo al elegir un archivo de intercambio.
#[test]
fn diag_exchange_dialog_filter_is_the_one_the_interface_wrote() {
    let mut desk = Desk::unlocked(DesktopMode::Viewer);
    desk.attempt(Action::ChooseExchange(ChooseExchange {
        filter: filter(WRITTEN),
    }));
    assert_eq!(*desk.dialogs.filters.borrow(), [WRITTEN]);
}
/// Y no deja rastro: ni en el registro ni en lo que vuelve a la interfaz.
#[test]
fn diag_dialog_filter_is_neither_logged_nor_projected() {
    let (_desk, view, events) = import_with_a_written_filter();
    let logged = serde_json::to_string(&events).unwrap_or_default();
    let projected = serde_json::to_string(&view).unwrap_or_default();
    assert!(!events.is_empty());
    assert!(!logged.contains(WRITTEN) && !projected.contains(WRITTEN));
}
