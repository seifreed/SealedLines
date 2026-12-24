//! Lo que se va a rechazar se rechaza antes de abrir un diálogo nativo o de
//! enseñar una vista de consentimiento, y ni un rechazo ni una cancelación
//! cuestan el trabajo de la persona.
use super::*;

/// Diálogos que no deben llegar a abrirse: abrir uno hace fallar la prueba.
struct NoDialogs;
impl Dialogs for NoDialogs {
    fn open(&self, _: FileKind, _: &DialogLabel) -> Option<PathBuf> {
        panic!("No debe abrirse el diálogo de elegir")
    }
    fn save(&self, _: &str) -> Option<PathBuf> {
        panic!("No debe abrirse el diálogo de guardar")
    }
}

/// Lector con su petición ya reservada y el expediente abierto. Devuelve el
/// nombre de la salida y la posición pedida.
fn viewer_with_request() -> (Desk, String, u16) {
    let (mut desk, requested) = Desk::with_request();
    let case = desk.open(DesktopMode::Viewer, &requested);
    let operation = case.operations[0].0.clone();
    (desk, operation, requested.requested)
}
/// Pide exportar otra vez la salida: no debe enseñarse ninguna vista de
/// consentimiento ni abrirse ningún diálogo. Devuelve el rechazo.
fn retry_refused(desk: &mut Desk, operation: String) -> View {
    let view = desk
        .controller
        .dispatch(Action::Retry(Retry { operation }), &NoDialogs);
    let Screen::Case { case } = &view.screen else {
        panic!("La persona sigue en su expediente")
    };
    // Lo que se rechaza es lo que la proyección ya no ofrecía.
    assert!(case.retryable.is_empty());
    assert_eq!(case.operations.len(), 1);
    view
}

#[test]
fn retry_of_a_cancelled_request_is_refused_before_the_consent_view() {
    let (mut desk, operation, position) = viewer_with_request();
    desk.run(Action::CancelRequest(CancelRequest { position }));
    let view = retry_refused(&mut desk, operation);
    assert_eq!(view.error, Some(Refusal::RequestMismatch));
}
#[test]
fn retry_of_a_satisfied_request_is_refused_before_the_consent_view() {
    let (mut desk, granted) = Desk::with_accepted_grant();
    let case = desk.open(DesktopMode::Viewer, &granted);
    let operation = case.operations[0].0.clone();
    let view = retry_refused(&mut desk, operation);
    assert_eq!(view.error, Some(Refusal::AlreadyExposed));
}
#[test]
fn retry_with_a_mismatched_comparison_is_refused_before_the_consent_view() {
    let (mut desk, operation, _) = viewer_with_request();
    let wrong = "0".repeat(64);
    assert!(
        desk.attempt(Action::Compare(Compare { id: wrong }))
            .error
            .is_some()
    );
    let view = retry_refused(&mut desk, operation);
    assert_eq!(view.error, Some(Refusal::CompareMismatch));
}

/// Etiqueta del expediente que deja emitido [`Desk::with_initial`].
const TAKEN: &str = "Redacción ficticia";

/// La etiqueta repetida se dice al pedir la vista, antes de firmar y de
/// cualquier diálogo: la persona sigue en el borrador y lo conserva.
#[test]
fn taken_label_is_refused_before_the_consent_view_and_keeps_the_draft() {
    let (mut desk, _) = Desk::with_initial();
    desk.unlock(DesktopMode::Source);
    desk.draft_of(&["Mensaje ficticio"]);
    let view = desk.controller.dispatch(
        Action::PreviewInitial(PreviewInitial {
            label: TAKEN.into(),
            slots: vec![1],
        }),
        &NoDialogs,
    );
    assert_eq!(view.error, Some(Refusal::LabelTaken));
    assert_eq!(view.error_code, Some("UI_INPUT"));
    assert!(matches!(view.screen, Screen::Draft { .. }));
    assert!(probe::has_draft(&desk.controller));
    // Con otra etiqueta, el mismo borrador se revisa sin rehacer nada.
    let view = desk.run(Action::PreviewInitial(PreviewInitial {
        label: "Otro destino ficticio".into(),
        slots: vec![1],
    }));
    assert!(matches!(view.screen, Screen::Preview { .. }));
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

/// Un rechazo que solo puede saberse tras firmar (la entrega no cabe en
/// códigos) gasta la vista, pero no deja a la persona ante una vista muerta
/// cuyo único botón descarta el borrador: vuelve al borrador, que conserva.
#[test]
fn late_refusal_of_the_initial_delivery_returns_to_the_draft() {
    let mut desk = Desk::unlocked(DesktopMode::Source);
    let ticket = oversized_ticket(&mut desk);
    let view = desk.attempt(Action::Commit(Commit {
        preview_id: ticket,
        confirm_all: true,
        codes: true,
    }));
    assert_eq!(view.error, Some(Refusal::CodesTooLarge));
    assert!(matches!(view.screen, Screen::Draft { .. }));
    assert!(probe::has_draft(&desk.controller));
}

/// La proyección ofrece «exportar otra vez» justo para lo que la acción
/// acepta: la petición pendiente sí, y la entrega de la fuente siempre.
#[test]
fn retryable_lists_the_outputs_whose_retry_is_accepted() {
    let (mut desk, requested) = Desk::with_request();
    let case = desk.open(DesktopMode::Viewer, &requested);
    let operation = case.operations[0].0.clone();
    assert_eq!(case.retryable, std::slice::from_ref(&operation));
    let view = desk.run(Action::Retry(Retry { operation }));
    assert!(matches!(view.screen, Screen::Preview { .. }));
    // Reactivada, la petición cancelada vuelve a ofrecerse.
    let position = requested.requested;
    let cancelled = case_of(desk.run(Action::CancelRequest(CancelRequest { position })));
    assert!(cancelled.retryable.is_empty());
    let again = case_of(desk.run(Action::ReactivateRequest(ReactivateRequest { position })));
    assert_eq!(again.retryable.len(), 1);
    let source = desk.open(DesktopMode::Source, &requested);
    assert_eq!(source.retryable, ["initial"]);
}

/// Una petición que el expediente no acepta se rechaza antes de preguntar
/// dónde guardarla.
#[test]
fn request_the_case_would_refuse_never_opens_the_save_dialog() {
    let (mut desk, granted) = Desk::with_accepted_grant();
    desk.open(DesktopMode::Viewer, &granted);
    let view = desk.controller.dispatch(
        Action::Request(Request {
            position: granted.requested,
            codes: false,
        }),
        &NoDialogs,
    );
    assert_eq!(view.error, Some(Refusal::AlreadyExposed));
    assert!(matches!(view.screen, Screen::Case { .. }));
}

/// Fuente con un borrador de un mensaje y su entrega a la vista: deja todo
/// el tramo visible. Devuelve el tique.
fn whole_range_ticket(desk: &mut Desk) -> String {
    desk.draft_of(&["Mensaje ficticio"]);
    preview_id(desk.run(Action::PreviewInitial(PreviewInitial {
        label: "Destino ficticio".into(),
        slots: vec![1],
    })))
}

/// Falta confirmar que todo el tramo quedará visible: se dice antes de
/// preguntar dónde guardar, y la persona vuelve a su borrador.
#[test]
fn missing_confirmation_never_opens_the_save_dialog_and_keeps_the_draft() {
    let mut desk = Desk::unlocked(DesktopMode::Source);
    let ticket = whole_range_ticket(&mut desk);
    let view = desk.controller.dispatch(
        Action::Commit(Commit {
            preview_id: ticket,
            confirm_all: false,
            codes: false,
        }),
        &NoDialogs,
    );
    assert_eq!(view.error, Some(Refusal::ConsentRequired));
    assert!(matches!(view.screen, Screen::Draft { .. }));
    assert!(probe::has_draft(&desk.controller));
}

/// Dejar la vista de una entrega inicial sin decidir vuelve al borrador, que
/// sigue en memoria; la vista queda retirada.
#[test]
fn cancelled_view_of_the_initial_delivery_returns_to_the_draft() {
    let mut desk = Desk::unlocked(DesktopMode::Source);
    let ticket = whole_range_ticket(&mut desk);
    let back = desk.run(Action::CancelPreview {});
    assert!(matches!(back.screen, Screen::Draft { .. }));
    assert!(probe::has_draft(&desk.controller));
    let late = desk.attempt(Action::Commit(Commit {
        preview_id: ticket,
        confirm_all: true,
        codes: true,
    }));
    assert_eq!(late.error_code, Some("UI_TICKET"));
    // El borrador se revisa otra vez y se emite sin rehacer nada.
    let ticket = whole_range_ticket_again(&mut desk);
    let shown = desk.run(Action::Commit(Commit {
        preview_id: ticket,
        confirm_all: true,
        codes: true,
    }));
    assert!(matches!(shown.screen, Screen::Codes { .. }));
}
/// Pide otra vez la vista del borrador que hay.
fn whole_range_ticket_again(desk: &mut Desk) -> String {
    preview_id(desk.run(Action::PreviewInitial(PreviewInitial {
        label: "Destino ficticio".into(),
        slots: vec![1],
    })))
}

/// Dejar sin decidir la vista de una salida reservada, o cancelar su
/// guardado, devuelve al expediente abierto y no a la lista.
#[test]
fn cancelled_retry_returns_to_the_case() {
    let (mut desk, issued) = Desk::with_initial();
    desk.open(DesktopMode::Source, &issued);
    let retry = || {
        Action::Retry(Retry {
            operation: "initial".into(),
        })
    };
    desk.run(retry());
    let back = case_of(desk.run(Action::CancelPreview {}));
    assert_eq!(back.receipt_id, issued.receipt_id);
    // Sin ruta en el diálogo de guardar: la persona lo canceló.
    let ticket = preview_id(desk.run(retry()));
    let cancelled = desk.run(Action::Commit(Commit {
        preview_id: ticket,
        confirm_all: false,
        codes: false,
    }));
    assert_eq!(cancelled.notice, Some(Notice::ExportCancelled));
    assert_eq!(case_of(cancelled).receipt_id, issued.receipt_id);
}

/// Cancelar el guardado de una petición deja a la persona en su expediente.
#[test]
fn cancelled_save_of_a_request_returns_to_the_case() {
    let (mut desk, issued) = Desk::with_initial();
    desk.unlock(DesktopMode::Viewer);
    desk.offer(issued.file.clone());
    let ticket = preview_id(desk.run(pick_exchange()));
    let accepted = desk.run(Action::AcceptDelivery(AcceptDelivery {
        preview_id: ticket,
    }));
    let position = previous_of(&accepted);
    let cancelled = desk.run(Action::Request(Request {
        position,
        codes: false,
    }));
    assert_eq!(cancelled.notice, Some(Notice::ExportCancelled));
    let case = case_of(cancelled);
    assert_eq!(case.receipt_id, issued.receipt_id);
    assert!(case.operations.is_empty());
}

/// Sin vista en pantalla no hay nada que dejar: la pantalla no cambia.
#[test]
fn cancel_preview_without_a_view_changes_nothing() {
    let mut desk = Desk::unlocked(DesktopMode::Source);
    desk.draft_of(&["Mensaje ficticio"]);
    let view = desk.run(Action::CancelPreview {});
    assert!(matches!(view.screen, Screen::Draft { .. }));
    assert!(probe::has_draft(&desk.controller));
}
