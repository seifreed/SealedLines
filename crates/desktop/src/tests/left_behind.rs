//! Lo que deja de valer cuando la persona sigue trabajando: la vista de una
//! entrega inicial tras tocar la conversación, y el expediente abierto tras
//! cerrar la sesión.
use super::*;

/// Fuente con un borrador de dos mensajes y su entrega a la vista. Devuelve
/// el identificador de la vista.
fn draft_under_review() -> (Desk, String) {
    let mut desk = Desk::unlocked(DesktopMode::Source);
    desk.draft_of(&["Mensaje ficticio uno", "Mensaje ficticio dos"]);
    let ticket = preview_id(desk.run(Action::PreviewInitial(PreviewInitial {
        label: "Destino ficticio".into(),
        slots: vec![1],
    })));
    (desk, ticket)
}
/// Algo que la persona hace con la entrega a la vista.
type Step = fn(&mut Desk) -> View;

/// Emitir como códigos la vista `preview_id`.
fn emit(desk: &mut Desk, preview_id: String) -> View {
    desk.attempt(Action::Commit(Commit {
        preview_id,
        confirm_all: true,
        codes: true,
        file: None,
    }))
}

/// Preparar otro tramo o pedir otra vista con una entrega a la vista la
/// retira, aunque lo pedido se rechace: lo que se revisó ya no es lo último
/// que la persona pidió ver.
#[test]
fn asking_for_another_range_or_view_withdraws_the_view_of_the_initial_delivery() {
    let steps: [(&str, Step); 2] = [
        ("otro tramo", |desk| {
            desk.attempt(Action::PrepareRange(PrepareRange { start: 1, end: 1 }))
        }),
        ("otra vista que se rechaza", |desk| {
            desk.attempt(Action::PreviewInitial(PreviewInitial {
                label: "Destino ficticio".into(),
                slots: vec![9],
            }))
        }),
    ];
    for (name, step) in steps {
        let (mut desk, ticket) = draft_under_review();
        assert!(step(&mut desk).error.is_some(), "{name}");
        let late = emit(&mut desk, ticket);
        assert_eq!(late.error, Some(Refusal::ReviewSelection), "{name}");
        assert_eq!(late.error_code, Some("UI_TICKET"), "{name}");
        assert!(!matches!(late.screen, Screen::Codes { .. }), "{name}");
    }
}

/// Con el borrador ya aceptado la conversación importada no está: marcar
/// una barrera o fijar el orden de las fechas se rechaza sin tocar la vista
/// que espera, que sigue decidiéndose.
#[test]
fn conversation_steps_refused_after_accepting_leave_the_view_decidable() {
    let steps: [(&str, Step); 2] = [
        ("barrera", |desk| {
            desk.attempt(Action::MarkBarrier(MarkBarrier { record: 2 }))
        }),
        ("orden de fechas", |desk| {
            desk.attempt(Action::SetDateOrder(SetDateOrder { day_first: true }))
        }),
    ];
    for (name, step) in steps {
        let (mut desk, ticket) = draft_under_review();
        assert_eq!(step(&mut desk).error, Some(Refusal::NoImport), "{name}");
        let shown = emit(&mut desk, ticket);
        assert_eq!(shown.error, None, "{name}");
        assert!(matches!(shown.screen, Screen::Codes { .. }), "{name}");
    }
}

/// Una vista que no existe se rechaza sin mover a la persona de donde
/// está: el borrador sigue en pantalla.
#[test]
fn unknown_view_is_refused_without_leaving_the_draft() {
    let mut desk = Desk::unlocked(DesktopMode::Source);
    desk.draft_of(&["Mensaje ficticio"]);
    let refused = emit(&mut desk, "vista-que-no-existe".into());
    assert_eq!(refused.error_code, Some("UI_TICKET"));
    assert!(matches!(refused.screen, Screen::Draft { .. }));
    assert!(probe::has_draft(&desk.controller));
}

/// Cerrar la sesión olvida qué expediente estaba abierto: al volver a
/// entrar, borrar no encuentra ninguno y lo guardado sigue ahí.
#[test]
fn closing_the_session_forgets_which_case_was_open() {
    let (mut desk, issued) = Desk::with_initial();
    desk.open(DesktopMode::Source, &issued);
    desk.run(Action::Lock {});
    desk.unlock(DesktopMode::Source);
    let refused = desk.attempt(Action::Delete(Delete { confirmed: true }));
    assert_eq!(refused.error, Some(Refusal::NoCase));
    assert_eq!(refused.error_code, Some("UI_STATE"));
    let Screen::Cases { cases, .. } = desk.run(Action::List(List { page: 0 })).screen else {
        panic!("Lista de expedientes")
    };
    assert_eq!(cases.len(), 1);
}

/// Bloquear retira de la memoria la vista que esperaba decisión, sin
/// aguardar a que la persona vuelva a entrar.
#[test]
fn locking_drops_the_view_that_awaited_a_decision() {
    let (mut desk, _ticket) = draft_under_review();
    assert!(probe::holds_view(&desk.controller));
    desk.run(Action::Lock {});
    assert!(!probe::holds_view(&desk.controller));
}

/// Dejar sin decidir una entrega recibida desde la lista, sin expediente
/// abierto, vuelve a la primera página de la lista.
#[test]
fn leaving_a_received_delivery_with_no_case_open_returns_to_the_first_page() {
    let (mut desk, issued) = Desk::with_initial();
    desk.unlock(DesktopMode::Viewer);
    desk.offer(issued.file.clone());
    desk.run(pick_exchange());
    let back = desk.run(Action::CancelPreview {});
    assert!(matches!(back.screen, Screen::Cases { page: 0, .. }));
}

/// Marcar una barrera desde la revisión de un tramo vuelve a la primera
/// página de la conversación.
#[test]
fn barrier_marked_from_the_range_review_returns_to_the_first_page() {
    let mut desk = Desk::unlocked(DesktopMode::Source);
    desk.import(
        ".txt",
        "21/12/26, 9:15 - Persona ficticia: uno\n21/12/26, 9:16 - Persona ficticia: dos\n"
            .as_bytes(),
    );
    desk.run(Action::PrepareRange(PrepareRange { start: 1, end: 1 }));
    let view = desk.run(Action::MarkBarrier(MarkBarrier { record: 2 }));
    assert!(matches!(view.screen, Screen::Import { page: 0, .. }));
}

/// La actividad de la persona aplaza el bloqueo por inactividad: cuenta
/// desde lo último que hizo, no desde que abrió.
#[test]
fn activity_postpones_the_idle_lock() {
    use sealedlines_app::policy::IDLE_LIMIT;
    let mut desk = Desk::unlocked(DesktopMode::Viewer);
    elapse(IDLE_LIMIT - Duration::from_secs(1));
    desk.run(Action::Interact {});
    elapse(Duration::from_secs(2));
    assert!(!desk.controller.view().locked);
    elapse(IDLE_LIMIT);
    assert!(desk.controller.view().locked);
}

/// Cada mensaje de un borrador lleva su número de orden, desde 1.
#[test]
fn draft_lines_are_numbered_in_order() {
    let mut desk = Desk::unlocked(DesktopMode::Source);
    let view = desk.draft_of(&["uno", "dos", "tres"]);
    let Screen::Draft { lines } = view.screen else {
        panic!("Borrador")
    };
    assert_eq!(revealed(&lines), [1, 2, 3]);
}

/// Volver a la lista cierra el expediente que estaba abierto: borrar desde
/// ahí no encuentra ninguno, y lo guardado sigue en la lista.
#[test]
fn returning_to_the_list_closes_the_open_case() {
    let (mut desk, issued) = Desk::with_initial();
    desk.open(DesktopMode::Source, &issued);
    desk.run(Action::List(List { page: 0 }));
    let refused = desk.attempt(Action::Delete(Delete { confirmed: true }));
    assert_eq!(refused.error, Some(Refusal::NoCase));
    let Screen::Cases { cases, .. } = desk.run(Action::List(List { page: 0 })).screen else {
        panic!("Lista de expedientes")
    };
    assert_eq!(cases.len(), 1);
}
