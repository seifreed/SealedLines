//! Lo que se dice a la persona y lo que consta de pasos que no fallan:
//! avisos, páginas a las que se vuelve y eventos del registro.
use super::*;

/// Borrar el expediente abierto lo dice y vuelve a la primera página de la
/// lista, donde ya no está.
#[test]
fn deleted_case_is_said_and_the_list_starts_again_without_it() {
    let (mut desk, issued) = Desk::with_initial();
    desk.open(DesktopMode::Source, &issued);
    let view = desk.run(Action::Delete(Delete { confirmed: true }));
    assert_eq!(view.notice, Some(Notice::CaseRemoved));
    let Screen::Cases { page, cases, .. } = view.screen else {
        panic!("Lista de expedientes")
    };
    assert_eq!((page, cases.len()), (0, 0));
}

/// Descartar el trabajo a medias vuelve a la primera página de la lista.
#[test]
fn discarded_work_returns_to_the_first_page_of_the_list() {
    let mut desk = Desk::unlocked(DesktopMode::Source);
    desk.draft_of(&["Mensaje ficticio"]);
    let view = desk.run(Action::Discard {});
    assert!(matches!(view.screen, Screen::Cases { page: 0, .. }));
    assert!(!probe::has_draft(&desk.controller));
}

/// Elegir modo consta una vez, con el modo elegido.
#[test]
fn diag_chosen_mode_is_noted_once_with_its_name() {
    let mut desk = Desk::memory();
    let (_, events) = capture(|| {
        desk.run(Action::SelectMode(SelectMode {
            mode: DesktopMode::Viewer,
        }))
    });
    let chosen = named(&events, "session.select_mode");
    assert_eq!(chosen.len(), 1, "{events:?}");
    assert_eq!(chosen[0]["mode"], "viewer");
    assert_eq!(chosen[0]["level"], "INFO");
}

/// Importar consta con lo que la persona hizo en el diálogo: eligió una
/// conversación o lo cerró.
#[test]
fn diag_import_notes_whether_a_conversation_was_chosen() {
    let mut desk = Desk::unlocked(DesktopMode::Source);
    let (_, events) = capture(|| desk.run(pick_transcript()));
    let started = named(&events, "import.started");
    assert_eq!(started.len(), 1, "{events:?}");
    assert_eq!(started[0]["result"], "cancelled");
    let transcript = "21/12/26, 9:15 - Persona ficticia: uno\n";
    desk.offer(desk.write("conversacion.txt", transcript.as_bytes()));
    let (_, events) = capture(|| desk.run(pick_transcript()));
    let started = named(&events, "import.started");
    assert_eq!(started.len(), 1, "{events:?}");
    assert_eq!(started[0]["result"], "selected");
    assert_eq!(started[0]["level"], "INFO");
    // La página de revisión que se prepara consta con su número y sus filas.
    let page = named(&events, "import.review_page");
    assert_eq!(page.len(), 1, "{events:?}");
    assert_eq!(
        (&page[0]["page"], &page[0]["count"]),
        (&Value::from(0), &Value::from(1))
    );
    assert_eq!(page[0]["level"], "TRACE");
}

/// Cerrar el diálogo de elegir un archivo de intercambio consta, con el modo.
#[test]
fn diag_cancelled_exchange_dialog_is_noted_with_the_mode() {
    let mut desk = Desk::unlocked(DesktopMode::Viewer);
    let (_, events) = capture(|| desk.run(pick_exchange()));
    let cancelled = named(&events, "exchange.dialog_cancelled");
    assert_eq!(cancelled.len(), 1, "{events:?}");
    assert_eq!(cancelled[0]["mode"], "viewer");
    assert_eq!(cancelled[0]["level"], "DEBUG");
}

/// Cancelar una petición pendiente y reactivarla constan, cada una una vez.
#[test]
fn diag_cancelled_and_reactivated_requests_are_noted() {
    let (mut desk, requested) = Desk::with_request();
    desk.open(DesktopMode::Viewer, &requested);
    let position = requested.requested;
    let (_, events) = capture(|| desk.run(Action::CancelRequest(CancelRequest { position })));
    assert_eq!(named(&events, "request.cancelled").len(), 1, "{events:?}");
    assert!(named(&events, "request.reactivated").is_empty());
    let (_, events) =
        capture(|| desk.run(Action::ReactivateRequest(ReactivateRequest { position })));
    assert_eq!(named(&events, "request.reactivated").len(), 1, "{events:?}");
    assert!(named(&events, "request.cancelled").is_empty());
}

/// La ampliación incorporada dice qué posición queda a la vista; repetirla
/// dice que ya estaba verificada.
#[test]
fn accepted_grant_says_which_position_it_revealed() {
    let (mut desk, granted) = Desk::with_grant();
    desk.open(DesktopMode::Viewer, &granted);
    let accept = |desk: &mut Desk| {
        desk.offer(granted.file.clone());
        let ticket = preview_id(desk.run(pick_exchange()));
        desk.run(Action::AcceptDelivery(AcceptDelivery {
            preview_id: ticket,
        }))
    };
    let position = granted.requested;
    assert_eq!(
        accept(&mut desk).notice,
        Some(Notice::GrantVerified { position })
    );
    assert_eq!(accept(&mut desk).notice, Some(Notice::AlreadyVerified));
}

/// Un archivo escrito cuya anotación en el almacén falla queda pendiente:
/// se dice así y la persona vuelve al expediente, donde puede repetirlo.
#[test]
fn written_file_that_cannot_be_marked_is_said_to_be_pending() {
    use sealedlines_app::Mode as StoreMode;
    let gate = MemoryGate::default();
    let mut desk = Desk::over(Box::new(gate.clone()));
    desk.unlock(DesktopMode::Source);
    desk.draft_of(&["Mensaje ficticio uno", "Mensaje ficticio dos"]);
    let ticket = preview_id(desk.run(Action::PreviewInitial(PreviewInitial {
        label: "Destino ficticio".into(),
        slots: vec![1],
    })));
    gate.store(StoreMode::Source).unwrap().refuse_mark(true);
    let file = desk.file("pendiente.slines");
    desk.save_to(file.clone());
    let view = desk.run(Action::Commit(Commit {
        preview_id: ticket,
        confirm_all: false,
        codes: false,
        file: None,
    }));
    assert_eq!(view.notice, Some(Notice::FilePending));
    assert!(file.is_file());
    let case = case_of(view);
    assert_eq!(case.operations.len(), 1);
    assert!(!case.operations[0].written);
}
