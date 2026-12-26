//! Una salida que no llega a tener destino: la persona cancela el diálogo de
//! guardar o elige un archivo que ya existe. No se compromete nada y no se
//! pierde lo que estaba revisando.
use super::*;
use stage::Staged;

/// La fuente abre la petición del lector. Devuelve el identificador de la
/// vista que queda a la espera de la decisión.
fn request_under_review() -> (Desk, Staged, String) {
    let (mut desk, requested) = Desk::with_request();
    desk.open(DesktopMode::Source, &requested);
    desk.offer(requested.file.clone());
    let ticket = preview_id(desk.run(pick_exchange()));
    (desk, requested, ticket)
}
/// Conceder la petición de la vista `preview_id`, como archivo.
fn approve(preview_id: String) -> Action {
    Action::Decide(Decide {
        preview_id,
        approve: true,
        confirm_all: false,
        codes: false,
        file: None,
    })
}
/// La vista de consentimiento que hay en pantalla.
fn preview_of(view: &View) -> &PreviewView {
    let Screen::Preview { preview } = &view.screen else {
        panic!("Vista de consentimiento")
    };
    preview
}

/// Auditoría 7, hallazgo 4: cancelar el guardado al conceder gastaba la
/// vista y devolvía al expediente; la petición no está guardada, así que
/// había que reabrir el archivo o leer otra vez todos los códigos. Ahora la
/// misma vista sigue en pantalla, con un identificador nuevo.
#[test]
fn cancelled_save_of_a_grant_keeps_the_request_under_review() {
    let (mut desk, requested, ticket) = request_under_review();
    let shown = desk.controller.view();
    let (cancelled, events) = capture(|| desk.run(approve(ticket.clone())));
    assert_eq!(cancelled.notice, Some(Notice::ExportCancelled));
    // La vista que vuelve a esperar consta como emitida, con su clase.
    let issued = named(&events, "consent.ticket_issued");
    assert_eq!(issued.len(), 1, "{events:?}");
    assert_eq!(issued[0]["purpose"], "grant");
    let (before, after) = (preview_of(&shown), preview_of(&cancelled));
    assert_ne!(after.id, ticket, "el identificador anterior ya se gastó");
    assert_eq!(
        after.id.len(),
        ticket.len(),
        "un identificador como el anterior"
    );
    assert_eq!(after.purpose, Purpose::Grant);
    assert_eq!(after.receipt_id, before.receipt_id);
    assert_eq!(after.positions, before.positions);
    // El identificador gastado no decide nada.
    let stale = desk.attempt(approve(ticket));
    assert_eq!(stale.error_code, Some("UI_TICKET"));
    // Nada se ha decidido: la petición sigue pendiente en el expediente.
    desk.offer(requested.file.clone());
    let again = preview_id(desk.run(pick_exchange()));
    let file = desk.file("ampliacion.slines");
    desk.save_to(file.clone());
    let granted = desk.run(approve(again));
    assert_eq!(granted.notice, Some(Notice::FileWritten));
    assert!(file.is_file());
}

/// Cancelar una vez y conceder a la siguiente, sin tocar nada más: es lo
/// que hace la persona que cerró el diálogo por error.
#[test]
fn grant_is_decided_from_the_same_view_after_a_cancelled_save() {
    let (mut desk, requested, ticket) = request_under_review();
    let kept = preview_id(desk.run(approve(ticket)));
    let file = desk.file("ampliacion.slines");
    desk.save_to(file.clone());
    let granted = desk.run(approve(kept));
    assert_eq!(granted.notice, Some(Notice::FileWritten));
    assert_eq!(case_of(granted).receipt_id, requested.receipt_id);
    assert!(file.is_file());
}

/// Reponer la vista no la rejuvenece: caduca cuando habría caducado.
#[test]
fn view_kept_after_a_cancelled_save_expires_when_it_would_have() {
    let (mut desk, _, ticket) = request_under_review();
    let lifetime = sealedlines_app::policy::TICKET_LIFETIME;
    elapse(lifetime - Duration::from_secs(2));
    desk.run(Action::Interact {});
    let kept = preview_id(desk.run(approve(ticket)));
    elapse(Duration::from_secs(3));
    desk.save_to(desk.file("ampliacion.slines"));
    let late = desk.attempt(approve(kept));
    assert_eq!(late.error_code, Some("UI_TICKET"));
    assert_eq!(slines_in(desk.temp.path()), 2, "inicial y petición");
}

/// Denegar no pregunta nada y no pasa por aquí: sigue cerrando la vista.
#[test]
fn denied_request_still_returns_to_the_case() {
    let (mut desk, requested, ticket) = request_under_review();
    let denied = desk.run(Action::Decide(Decide {
        preview_id: ticket,
        approve: false,
        confirm_all: false,
        codes: false,
        file: None,
    }));
    assert_eq!(denied.notice, Some(Notice::RequestDenied));
    assert_eq!(case_of(denied).receipt_id, requested.receipt_id);
}

/// Auditoría 7: el diálogo del sistema ofrece reemplazar un archivo y una
/// salida nunca sustituye nada. Antes la ampliación se firmaba, se reservaba
/// y quedaba «pendiente»; ahora se dice antes de comprometer nada y la
/// petición sigue en revisión.
#[test]
fn grant_over_an_existing_file_is_refused_before_signing_and_keeps_the_view() {
    let (mut desk, requested, ticket) = request_under_review();
    let taken = desk.write("ocupado.slines", b"sintetico");
    desk.save_to(taken.clone());
    let (refused, events) = capture(|| desk.attempt(approve(ticket)));
    assert_eq!(refused.error, Some(Refusal::DestinationTaken));
    assert_eq!(refused.error_code, Some("UI_INPUT"));
    assert_eq!(std::fs::read(&taken).unwrap(), b"sintetico");
    let refusal = named(&events, "file.overwrite_refused");
    assert_eq!(refusal.len(), 1);
    assert_eq!(refusal[0]["step"], "choose");
    assert!(named(&events, "consent.decided").is_empty());
    // Con otro nombre, la misma vista concede.
    let kept = preview_of(&refused).id.clone();
    let free = desk.file("libre.slines");
    desk.save_to(free.clone());
    let granted = desk.run(approve(kept));
    assert_eq!(granted.notice, Some(Notice::FileWritten));
    assert_eq!(case_of(granted).receipt_id, requested.receipt_id);
    assert!(free.is_file());
}

/// La entrega inicial sobre un archivo que ya existe: no se crea ningún
/// expediente y la persona vuelve a su borrador, que conserva.
#[test]
fn initial_delivery_over_an_existing_file_creates_no_case_and_keeps_the_draft() {
    let mut desk = Desk::unlocked(DesktopMode::Source);
    desk.draft_of(&["Mensaje ficticio"]);
    let ticket = preview_id(desk.run(Action::PreviewInitial(PreviewInitial {
        label: "Destino ficticio".into(),
        slots: vec![1],
    })));
    let taken = desk.write("ocupado.slines", b"sintetico");
    desk.save_to(taken.clone());
    let refused = desk.attempt(Action::Commit(Commit {
        preview_id: ticket,
        confirm_all: true,
        codes: false,
        file: None,
    }));
    assert_eq!(refused.error, Some(Refusal::DestinationTaken));
    assert!(matches!(refused.screen, Screen::Draft { .. }));
    assert!(probe::has_draft(&desk.controller));
    assert_eq!(std::fs::read(&taken).unwrap(), b"sintetico");
    assert!(
        probe::store(&mut desk.controller)
            .list_cases(0)
            .unwrap()
            .is_empty()
    );
}

/// La petición del lector sobre un archivo que ya existe: no se reserva
/// ninguna salida y el expediente sigue en pantalla.
#[test]
fn request_over_an_existing_file_reserves_nothing() {
    let (mut desk, issued) = Desk::with_initial();
    desk.unlock(DesktopMode::Viewer);
    desk.offer(issued.file.clone());
    let ticket = preview_id(desk.run(pick_exchange()));
    let accepted = desk.run(Action::AcceptDelivery(AcceptDelivery {
        preview_id: ticket,
    }));
    let position = previous_of(&accepted);
    desk.save_to(issued.file.clone());
    let refused = desk.attempt(Action::Request(Request {
        position,
        codes: false,
        file: None,
    }));
    assert_eq!(refused.error, Some(Refusal::DestinationTaken));
    let case = case_of(refused);
    assert_eq!(case.receipt_id, issued.receipt_id);
    assert!(case.operations.is_empty());
}

/// Repetir una salida reservada sobre un archivo que ya existe: la salida
/// sigue reservada en el expediente, al que se vuelve.
#[test]
fn retry_over_an_existing_file_returns_to_the_case() {
    let (mut desk, issued) = Desk::with_initial();
    desk.open(DesktopMode::Source, &issued);
    let ticket = preview_id(desk.run(Action::Retry(Retry {
        operation: "initial".into(),
    })));
    desk.save_to(issued.file.clone());
    let refused = desk.attempt(Action::Commit(Commit {
        preview_id: ticket,
        confirm_all: false,
        codes: false,
        file: None,
    }));
    assert_eq!(refused.error, Some(Refusal::DestinationTaken));
    let case = case_of(refused);
    assert_eq!(retryable(&case), ["initial"]);
}

/// Algo que la persona hace con la petición a la vista.
type Step = fn(&mut Desk, &Staged) -> View;

/// Hace `step` con la petición a la vista y después intenta concederla con
/// el identificador que tenía, eligiendo un archivo. Devuelve la respuesta y
/// si el archivo llegó a escribirse.
fn granted_after(step: Step) -> (View, bool) {
    let (mut desk, requested, ticket) = request_under_review();
    step(&mut desk, &requested);
    let file = desk.file("tras-el-paso.slines");
    desk.save_to(file.clone());
    let decided = desk.attempt(approve(ticket));
    (decided, file.is_file())
}

/// Salir de la vista de una petición la retira: lo que se revisó ya no está
/// en pantalla, y su identificador no concede nada después.
#[test]
fn leaving_the_view_of_a_request_withdraws_it() {
    const TRANSCRIPT: &str = "21/12/26, 9:15 - Persona ficticia: uno\n";
    let steps: [(&str, Step); 5] = [
        ("lista", |desk, _| desk.run(Action::List(List { page: 0 }))),
        ("expediente", |desk, staged| {
            let id = staged.receipt_id.clone();
            desk.run(Action::OpenCase(OpenCase { id }))
        }),
        ("otro destinatario", |desk, _| {
            desk.run(Action::ShareAgain {})
        }),
        ("descartar", |desk, _| desk.run(Action::Discard {})),
        ("importar", |desk, _| {
            desk.offer(desk.write("conversacion.txt", TRANSCRIPT.as_bytes()));
            desk.run(pick_transcript())
        }),
    ];
    for (name, step) in steps {
        let (decided, written) = granted_after(step);
        assert_eq!(decided.error, Some(Refusal::ReviewSelection), "{name}");
        assert_eq!(decided.error_code, Some("UI_TICKET"), "{name}");
        assert!(!written, "{name}");
    }
}

/// Lo que no cambia de pantalla no retira la vista: un diálogo cancelado,
/// el lector abierto y cerrado, o una acción rechazada.
#[test]
fn staying_on_the_view_of_a_request_keeps_it_decidable() {
    let steps: [(&str, Step); 5] = [
        ("importar, cancelado", |desk, _| desk.run(pick_transcript())),
        ("archivo, cancelado", |desk, _| desk.run(pick_exchange())),
        ("lector abierto y cerrado", |desk, _| {
            desk.run(Action::ScanStart {});
            desk.run(Action::ScanCancel {})
        }),
        ("actividad", |desk, _| desk.run(Action::Interact {})),
        ("retirar códigos que no hay", |desk, _| {
            desk.attempt(Action::CodesDone {})
        }),
    ];
    for (name, step) in steps {
        let (decided, written) = granted_after(step);
        assert_eq!(decided.error, None, "{name}");
        assert_eq!(decided.notice, Some(Notice::FileWritten), "{name}");
        assert!(written, "{name}");
    }
}
