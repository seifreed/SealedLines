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
    assert!(
        matches!(view.screen, Screen::Case { .. }),
        "La persona sigue en su expediente"
    );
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
