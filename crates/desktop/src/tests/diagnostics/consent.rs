//! Vistas de consentimiento: el tique que se emite, por qué se rechaza y la
//! decisión, que se anota una sola vez.
use super::*;

/// Decidir con una vista ausente, distinta o caducada se rechaza con su motivo.
fn assert_ticket_rejected(desk: &mut Desk, preview_id: String, reason: &str) {
    let (view, events) = capture(|| {
        desk.attempt(Action::Decide(Decide {
            preview_id,
            approve: true,
            confirm_all: false,
            codes: false,
            file: None,
        }))
    });
    assert_eq!(view.error, Some(Refusal::ReviewSelection));
    let events_rejected = named(&events, "consent.ticket_rejected");
    assert_eq!(events_rejected.len(), 1);
    assert_eq!(events_rejected[0]["reason"], reason);
    assert_eq!(events_rejected[0]["level"], "WARN");
    assert_eq!(
        named(&events, "operation.completed")[0]["error_code"],
        "UI_TICKET"
    );
    assert!(named(&events, "consent.decided").is_empty());
}
/// Fuente abierta con la petición del lector esperando en su archivo.
fn source_with_request() -> (Desk, PathBuf) {
    let (mut desk, requested) = Desk::with_request();
    desk.unlock(DesktopMode::Source);
    (desk, requested.file)
}

#[test]
fn diag_decision_without_a_preview_is_rejected_as_missing() {
    let (mut desk, _) = source_with_request();
    assert_ticket_rejected(&mut desk, "sin-vista".into(), "missing");
}
#[test]
fn diag_opened_request_issues_a_grant_ticket() {
    let (mut desk, request) = source_with_request();
    desk.offer(request);
    let (view, events) = capture(|| desk.attempt(pick_exchange()));
    let issued = named(&events, "consent.ticket_issued");
    assert_eq!(issued.len(), 1);
    assert_eq!(issued[0]["purpose"], "grant");
    assert_eq!(issued[0]["level"], "DEBUG");
    let _ = preview_id(view);
}
/// Cada clase de vista consta con su palabra: la entrega inicial, la que se
/// recibe y la salida que se repite.
#[test]
fn diag_each_kind_of_view_is_issued_with_its_own_purpose() {
    let purpose_of = |events: &[Value]| {
        let issued = named(events, "consent.ticket_issued");
        assert_eq!(issued.len(), 1, "{events:?}");
        issued[0]["purpose"].as_str().unwrap().to_owned()
    };
    let mut desk = Desk::unlocked(DesktopMode::Source);
    desk.draft_of(&["Mensaje ficticio uno", "Mensaje ficticio dos"]);
    let (_, events) = capture(|| {
        desk.run(Action::PreviewInitial(PreviewInitial {
            label: "Destino ficticio".into(),
            slots: vec![1],
        }))
    });
    assert_eq!(purpose_of(&events), "initial");
    let (mut desk, requested) = Desk::with_request();
    let case = desk.open(DesktopMode::Viewer, &requested);
    let operation = case.operations[0].name.clone();
    let (_, events) = capture(|| desk.run(Action::Retry(Retry { operation })));
    assert_eq!(purpose_of(&events), "retry");
    let (mut desk, granted) = Desk::with_grant();
    desk.open(DesktopMode::Viewer, &granted);
    desk.offer(granted.file.clone());
    let (_, events) = capture(|| desk.run(pick_exchange()));
    assert_eq!(purpose_of(&events), "delivery");
}

#[test]
fn diag_decision_on_another_preview_is_rejected_as_mismatch() {
    let (mut desk, request) = source_with_request();
    desk.offer(request);
    desk.run(pick_exchange());
    assert_ticket_rejected(&mut desk, "otra-vista".into(), "mismatch");
}
#[test]
fn diag_decision_on_an_old_preview_is_rejected_as_expired() {
    let (mut desk, request) = source_with_request();
    desk.offer(request);
    let ticket = preview_id(desk.run(pick_exchange()));
    elapse(Duration::from_secs(121));
    assert_ticket_rejected(&mut desk, ticket, "expired");
}

/// Decisión de consentimiento: denegar y después aprobar.
#[test]
fn diag_consent_decisions_are_logged_once() {
    let (mut desk, request) = source_with_request();
    for approve in [false, true] {
        desk.offer(request.clone());
        let ticket = preview_id(desk.run(pick_exchange()));
        if approve {
            desk.save_to(desk.file("grant.slines"));
        }
        let (view, events) = capture(|| {
            desk.attempt(Action::Decide(Decide {
                preview_id: ticket,
                approve,
                confirm_all: false,
                codes: false,
                file: None,
            }))
        });
        assert_eq!(view.error, None);
        let decided = named(&events, "consent.decided");
        assert_eq!(decided.len(), 1);
        assert_eq!(decided[0]["approve"], approve);
        assert_eq!(decided[0]["level"], "INFO");
        assert_eq!(decided[0]["operation"], "decide");
        // Concedida, el archivo escrito lo anota la aplicación; denegada,
        // no hay más que la decisión.
        assert_eq!(
            named(&events, "delivery.written").len(),
            usize::from(approve)
        );
        assert_eq!(info_names(&events).len(), 1 + usize::from(approve));
    }
}
