//! Intercambio por archivos entre la fuente y el lector. Cada etapa es una
//! prueba sobre almacenes en memoria que parte del estado que deja la
//! anterior, preparado sin el controlador; la última lo recorre entero sobre
//! SQLCipher y disco reales.
use super::*;

/// Lo que deja la fuente al emitir la entrega inicial.
struct Issued {
    /// Tique de la vista de consentimiento, ya gastado.
    ticket: String,
    receipt_id: String,
    file: PathBuf,
}

/// La fuente importa el ejemplo, fija el tramo y emite la entrega inicial.
fn source_issues_initial(desk: &mut Desk) -> Issued {
    desk.unlock(DesktopMode::Source);
    desk.offer(desk.write(
        "android.txt",
        include_bytes!("../../../../examples/whatsapp/android.txt"),
    ));
    desk.run(pick_transcript());
    desk.run(Action::PrepareRange(PrepareRange { start: 2, end: 4 }));
    desk.run(Action::AcceptRange(AcceptRange {
        boundaries: true,
        participants: true,
        warnings: true,
    }));
    let ticket = preview_id(desk.run(Action::PreviewInitial(PreviewInitial {
        label: "Redacción ficticia".into(),
        slots: vec![3],
    })));
    let initial = desk.file("initial.slines");
    desk.save_to(initial.clone());
    let view = desk.run(Action::Commit(Commit {
        preview_id: ticket.clone(),
        confirm_all: false,
        codes: false,
        file: None,
    }));
    let Screen::Case { case } = view.screen else {
        panic!("Caso guardado")
    };
    Issued {
        ticket,
        receipt_id: case.receipt_id,
        file: initial,
    }
}
/// El tique de una entrega ya emitida no vale una segunda vez.
fn assert_ticket_is_spent(desk: &mut Desk, ticket: String) {
    let refused = desk.attempt(Action::Commit(Commit {
        preview_id: ticket,
        confirm_all: false,
        codes: false,
        file: None,
    }));
    assert_eq!(refused.error, Some(Refusal::ReviewSelection));
    assert_eq!(refused.error_code, Some("UI_TICKET"));
}
/// El lector abre la entrega: tiene delante el resumen verificado.
fn viewer_opens(desk: &mut Desk, initial: PathBuf) -> View {
    desk.unlock(DesktopMode::Viewer);
    desk.offer(initial);
    desk.run(pick_exchange())
}
/// El resumen no enseña ningún texto, ni el entregado ni el privado.
fn assert_summary_shows_no_text(view: &View) {
    let json = serde_json::to_string(&view).unwrap();
    assert!(!json.contains("Si haces"));
    assert!(!json.contains("La cita"));
}
/// El lector acepta lo que hay en el resumen.
fn viewer_accepts(desk: &mut Desk, summary: View) -> View {
    let ticket = preview_id(summary);
    desk.run(Action::AcceptDelivery(AcceptDelivery {
        preview_id: ticket,
    }))
}
/// Aceptada la entrega inicial, se lee el 03 y nada de lo demás.
fn assert_only_the_delivery_is_read(view: &View) {
    let json = serde_json::to_string(&view).unwrap();
    assert!(json.contains("Si haces"));
    assert!(!json.contains("La cita"));
    // Los participantes viajan con alias, nunca con su nombre: del 03, que
    // escribió Álex, se lee «B», y el alias de Iris no acompaña a nada.
    assert!(!json.contains("Iris") && !json.contains("Álex"));
    let lines = &serde_json::to_value(view).unwrap()["screen"]["case"]["lines"];
    let aliases: Vec<&Value> = lines
        .as_array()
        .unwrap()
        .iter()
        .filter(|line| line["kind"] == "revealed")
        .map(|line| &line["alias"])
        .collect();
    assert_eq!(aliases, [&serde_json::json!([{ "text": "B" }])]);
}
/// El lector pide el mensaje anterior, cancela la petición y la reactiva.
/// Devuelve el archivo de la petición.
fn viewer_requests(desk: &mut Desk, accepted: &View) -> PathBuf {
    let position = previous_of(accepted);
    let request = desk.file("request.slines");
    desk.save_to(request.clone());
    desk.run(Action::Request(Request {
        position,
        codes: false,
        file: None,
    }));
    desk.run(Action::CancelRequest(CancelRequest { position }));
    desk.run(Action::ReactivateRequest(ReactivateRequest { position }));
    request
}
/// La fuente aprueba la petición. Devuelve el archivo de la ampliación.
fn source_grants(desk: &mut Desk, request: PathBuf) -> PathBuf {
    desk.unlock(DesktopMode::Source);
    desk.offer(request);
    let ticket = preview_id(desk.run(pick_exchange()));
    let grant = desk.file("grant.slines");
    desk.save_to(grant.clone());
    desk.run(Action::Decide(Decide {
        preview_id: ticket,
        approve: true,
        confirm_all: false,
        codes: false,
        file: None,
    }));
    grant
}
/// El lector abre su expediente e incorpora la ampliación.
fn viewer_accepts_grant(desk: &mut Desk, id: String, grant: PathBuf) -> View {
    desk.unlock(DesktopMode::Viewer);
    desk.run(Action::OpenCase(OpenCase { id }));
    desk.offer(grant);
    let ticket = preview_id(desk.run(pick_exchange()));
    desk.run(Action::AcceptDelivery(AcceptDelivery {
        preview_id: ticket,
    }))
}
/// Incorporada la ampliación, se lee el 02 y el 01 sigue privado.
fn assert_the_grant_is_read(view: &View) {
    let json = serde_json::to_string(&view).unwrap();
    assert!(json.contains("Voy a denunciar"));
    assert!(!json.contains("La cita"));
}
/// Al bloquear, lo concedido deja de estar en la vista.
fn assert_lock_clears_the_grant(desk: &mut Desk) {
    desk.run(Action::Lock {});
    assert!(
        !serde_json::to_string(&desk.controller.view())
            .unwrap()
            .contains("Voy a denunciar")
    );
}

#[test]
fn v02_source_issues_the_initial_delivery_as_a_file() {
    let mut desk = Desk::memory();
    let Issued {
        receipt_id: id,
        file: initial,
        ..
    } = source_issues_initial(&mut desk);
    assert!(!id.is_empty());
    assert!(initial.is_file());
}
#[test]
fn v02_ticket_of_an_issued_delivery_is_single_use() {
    let mut desk = Desk::memory();
    let issued = source_issues_initial(&mut desk);
    assert_ticket_is_spent(&mut desk, issued.ticket);
}
#[test]
fn v05_summary_of_a_delivery_shows_no_message_text() {
    let (mut desk, issued) = Desk::with_initial();
    let summary = viewer_opens(&mut desk, issued.file);
    assert_summary_shows_no_text(&summary);
}
#[test]
fn v05_accepted_delivery_shows_only_what_was_delivered() {
    let (mut desk, issued) = Desk::with_initial();
    let summary = viewer_opens(&mut desk, issued.file);
    let accepted = viewer_accepts(&mut desk, summary);
    assert_only_the_delivery_is_read(&accepted);
}
/// V15: la petición cancelada y reactivada es la misma, y sigue en su archivo.
#[test]
fn v05_request_cancelled_and_reactivated_is_written_as_a_file() {
    let (mut desk, issued) = Desk::with_initial();
    let summary = viewer_opens(&mut desk, issued.file);
    let accepted = viewer_accepts(&mut desk, summary);
    let request = viewer_requests(&mut desk, &accepted);
    assert!(request.is_file());
}
#[test]
fn v05_source_grants_the_request_as_a_file() {
    let (mut desk, requested) = Desk::with_request();
    let grant = source_grants(&mut desk, requested.file);
    assert!(grant.is_file());
}
#[test]
fn v15_accepted_grant_shows_the_requested_message_and_no_other() {
    let (mut desk, granted) = Desk::with_grant();
    let view = viewer_accepts_grant(&mut desk, granted.receipt_id, granted.file);
    assert_the_grant_is_read(&view);
}
#[test]
fn v15_lock_leaves_nothing_of_the_grant_in_the_view() {
    let (mut desk, granted) = Desk::with_grant();
    viewer_accepts_grant(&mut desk, granted.receipt_id, granted.file);
    assert_lock_clears_the_grant(&mut desk);
}
/// V02, V05 y V15 de corrido sobre SQLCipher y disco reales: cada etapa
/// cumple lo mismo que en memoria.
#[test]
fn exchange_over_real_stores_passes_every_stage() {
    let mut desk = Desk::disk();
    let issued = source_issues_initial(&mut desk);
    assert_ticket_is_spent(&mut desk, issued.ticket);
    let summary = viewer_opens(&mut desk, issued.file);
    assert_summary_shows_no_text(&summary);
    let accepted = viewer_accepts(&mut desk, summary);
    assert_only_the_delivery_is_read(&accepted);
    let request = viewer_requests(&mut desk, &accepted);
    let grant = source_grants(&mut desk, request);
    let view = viewer_accepts_grant(&mut desk, issued.receipt_id, grant);
    assert_the_grant_is_read(&view);
    assert_lock_clears_the_grant(&mut desk);
}
