//! Una acción que pregunta algo a la persona se parte en dos y deja libre el
//! controlador mientras ella contesta: revocar la sesión con el diálogo
//! abierto cierra el almacén en el acto y descarta lo que la acción dejó a
//! medias, y la respuesta que llega después no se aplica (decisión 0037).
use super::*;
use crate::{Asking, Question, Step};

/// Empieza una acción que debe quedarse en una pregunta.
fn ask(desk: &mut Desk, action: Action) -> Asking {
    match desk.controller.begin(action) {
        Step::Ask(asking) => asking,
        Step::Done(_) => panic!("La acción debía preguntar"),
    }
}
/// Fuente con un borrador de un mensaje y su vista de consentimiento.
/// Devuelve el tique.
fn reviewed_draft() -> (Desk, String) {
    let mut desk = Desk::unlocked(DesktopMode::Source);
    desk.draft_of(&["Mensaje ficticio"]);
    let ticket = preview_id(desk.run(Action::PreviewInitial(PreviewInitial {
        label: "Destino ficticio".into(),
        slots: vec![1],
    })));
    (desk, ticket)
}
/// Emitir como archivo lo que enseñaba la vista `preview_id`.
fn commit_to_file(preview_id: String, file: Option<OutputName>) -> Action {
    Action::Commit(Commit {
        preview_id,
        confirm_all: true,
        codes: false,
        file,
    })
}
/// La respuesta dice que el almacén está bloqueado y no hay nada abierto.
fn assert_answered_locked(desk: &Desk, view: &View) {
    assert_eq!(view.error_code, Some("UI_LOCKED"));
    assert_eq!(view.error, Some(Refusal::UnlockFirst));
    assert!(view.locked);
    assert!(!probe::is_open(&desk.controller));
    assert!(!probe::has_draft(&desk.controller));
}

/// Auditoría 8, B1: con el diálogo de guardar abierto el controlador está
/// libre. La revocación cierra el almacén y tira el borrador sin esperar a
/// la respuesta, y la ruta elegida después no recibe nada.
#[test]
fn revocation_while_the_save_dialog_is_open_closes_the_store_at_once() {
    let (mut desk, ticket) = reviewed_draft();
    let asking = ask(&mut desk, commit_to_file(ticket, None));
    assert!(matches!(asking.question(), Question::Save { name: None }));
    desk.controller.lock();
    assert!(!probe::is_open(&desk.controller));
    assert!(!probe::has_draft(&desk.controller));
    let file = desk.file("tarde.slines");
    let view = desk.controller.resume(asking, Some(file.clone()));
    assert_answered_locked(&desk, &view);
    assert!(!file.exists());
}

/// Lo mismo con el diálogo de elegir una conversación: lo elegido después
/// de la revocación no se importa.
#[test]
fn revocation_while_the_open_dialog_is_open_imports_nothing() {
    let mut desk = Desk::unlocked(DesktopMode::Source);
    let chat = desk.write("chat.txt", b"21/12/26, 9:15 - Iris: Mensaje ficticio\n");
    let asking = ask(&mut desk, pick_transcript());
    let Question::Open { kind, filter } = asking.question() else {
        panic!("Diálogo de elegir")
    };
    assert_eq!((*kind, filter.as_str()), (FileKind::Transcript, FILTER));
    assert!(desk.controller.awaits(&asking));
    desk.controller.lock();
    assert!(!desk.controller.awaits(&asking));
    let view = desk.controller.resume(asking, Some(chat));
    assert_answered_locked(&desk, &view);
    assert!(matches!(view.screen, Screen::Unlock { exists: true }));
}

/// Y con el de elegir un archivo de intercambio.
#[test]
fn revocation_while_choosing_an_exchange_opens_nothing() {
    let (mut desk, issued) = Desk::with_initial();
    desk.unlock(DesktopMode::Viewer);
    let asking = ask(&mut desk, pick_exchange());
    assert!(matches!(
        asking.question(),
        Question::Open {
            kind: FileKind::Exchange,
            ..
        }
    ));
    desk.controller.lock();
    let view = desk.controller.resume(asking, Some(issued.file));
    assert_answered_locked(&desk, &view);
}

/// La petición del lector y la concesión de la fuente también sueltan el
/// controlador: revocadas a medias, no escriben ni deciden nada.
#[test]
fn revocation_while_saving_a_request_or_a_grant_writes_nothing() {
    let (mut desk, requested) = Desk::with_request();
    desk.open(DesktopMode::Source, &requested);
    desk.offer(requested.file.clone());
    let ticket = preview_id(desk.run(pick_exchange()));
    let asking = ask(
        &mut desk,
        Action::Decide(Decide {
            preview_id: ticket,
            approve: true,
            confirm_all: false,
            codes: false,
            file: None,
        }),
    );
    desk.controller.lock();
    let grant = desk.file("ampliacion-tarde.slines");
    let (view, events) = capture(|| desk.controller.resume(asking, Some(grant.clone())));
    assert_answered_locked(&desk, &view);
    assert!(named(&events, "consent.decided").is_empty());
    assert!(!grant.exists());

    let (mut desk, issued) = Desk::with_initial();
    desk.unlock(DesktopMode::Viewer);
    desk.offer(issued.file.clone());
    let ticket = preview_id(desk.run(pick_exchange()));
    let accepted = desk.run(Action::AcceptDelivery(AcceptDelivery {
        preview_id: ticket,
    }));
    let position = previous_of(&accepted);
    let asking = ask(
        &mut desk,
        Action::Request(Request {
            position,
            codes: false,
            file: None,
        }),
    );
    desk.controller.lock();
    let request = desk.file("solicitud-tarde.slines");
    let (view, events) = capture(|| desk.controller.resume(asking, Some(request.clone())));
    assert_answered_locked(&desk, &view);
    assert!(named(&events, "request.created").is_empty());
    assert!(!request.exists());
}

/// Volver a abrir el almacén no resucita la pregunta: la sesión en la que
/// se hizo ya no existe y su respuesta se descarta sin tocar nada.
#[test]
fn answer_to_a_question_of_a_closed_session_is_discarded_after_reopening() {
    let (mut desk, ticket) = reviewed_draft();
    let asking = ask(&mut desk, commit_to_file(ticket, None));
    desk.controller.lock();
    desk.unlock(DesktopMode::Source);
    let before = serde_json::to_value(desk.controller.view()).unwrap();
    let file = desk.file("otra-sesion.slines");
    let view = desk.controller.resume(asking, Some(file.clone()));
    assert_eq!(view.error, None);
    assert_eq!(serde_json::to_value(&view).unwrap(), before);
    assert!(!file.exists());
    assert!(matches!(view.screen, Screen::Cases { ref cases, .. } if cases.is_empty()));
}

/// Las acciones que protegen no esperan a la respuesta: bloquear, volver al
/// inicio y el borrado de pánico cierran con la pregunta abierta, y la
/// respuesta se descarta.
#[test]
fn protective_actions_run_with_a_question_open_and_discard_its_answer() {
    let protective = [
        r#"{"type":"lock"}"#,
        r#"{"type":"home"}"#,
        r#"{"type":"panic","scope":"all","confirmed":true}"#,
    ];
    for json in protective {
        let (mut desk, ticket) = reviewed_draft();
        let asking = ask(&mut desk, commit_to_file(ticket, None));
        let closed = desk.run(serde_json::from_str(json).unwrap());
        assert!(closed.locked, "{json}");
        let file = desk.file("tarde.slines");
        let view = desk.controller.resume(asking, Some(file.clone()));
        assert_answered_locked(&desk, &view);
        assert!(!file.exists(), "{json}");
    }
}

/// El bloqueo por inactividad se aplica con el diálogo abierto: el sondeo
/// del adaptador lo encuentra vencido sin esperar a la respuesta.
#[test]
fn idle_lock_applies_while_the_dialog_is_open() {
    let (mut desk, ticket) = reviewed_draft();
    let asking = ask(&mut desk, commit_to_file(ticket, None));
    elapse(sealedlines_app::policy::IDLE_LIMIT + Duration::from_secs(1));
    assert!(desk.controller.view().locked);
    assert!(!probe::has_draft(&desk.controller));
    let file = desk.file("tarde.slines");
    let view = desk.controller.resume(asking, Some(file.clone()));
    assert_answered_locked(&desk, &view);
    assert!(!file.exists());
}

/// Y también sin sondeo: si el plazo de inactividad vence con el diálogo
/// abierto y nadie mira entretanto, es la propia respuesta la que encuentra
/// la sesión vencida, la cierra y no escribe nada.
#[test]
fn answer_that_arrives_after_the_idle_limit_finds_the_session_closed() {
    let (mut desk, ticket) = reviewed_draft();
    let asking = ask(&mut desk, commit_to_file(ticket, None));
    elapse(sealedlines_app::policy::IDLE_LIMIT + Duration::from_secs(1));
    let file = desk.file("tarde.slines");
    let view = desk.controller.resume(asking, Some(file.clone()));
    assert_answered_locked(&desk, &view);
    assert!(!file.exists());
}

/// El sondeo no retira la pregunta: la respuesta que llega después se
/// aplica como si el controlador hubiera estado tomado.
#[test]
fn polling_keeps_the_question_open() {
    let (mut desk, ticket) = reviewed_draft();
    let asking = ask(&mut desk, commit_to_file(ticket, None));
    desk.run(Action::Status {});
    desk.run(Action::Interact {});
    assert!(desk.controller.awaits(&asking));
    let file = desk.file("entrega.slines");
    let view = desk.controller.resume(asking, Some(file.clone()));
    assert_eq!(view.error, None);
    assert_eq!(view.notice, Some(Notice::FileWritten));
    assert!(file.is_file());
}

/// Otra acción de la persona deja la pregunta sin efecto: su respuesta no
/// se aplica a un estado que ya es otro.
#[test]
fn another_action_withdraws_the_question() {
    let (mut desk, ticket) = reviewed_draft();
    let asking = ask(&mut desk, commit_to_file(ticket, None));
    desk.run(Action::Discard {});
    assert!(!desk.controller.awaits(&asking));
    let file = desk.file("descartada.slines");
    let view = desk.controller.resume(asking, Some(file.clone()));
    assert_eq!(view.error, None);
    assert!(matches!(view.screen, Screen::Cases { ref cases, .. } if cases.is_empty()));
    assert!(!file.exists());
}

/// La operación del diagnóstico es una sola aunque la acción se parta: lo
/// que ocurre al contestar lleva el identificador de lo que ocurrió al
/// empezar, y el rechazo queda anotado en ella.
#[test]
fn both_halves_of_an_action_belong_to_one_operation() {
    let (mut desk, requested) = Desk::with_request();
    desk.open(DesktopMode::Source, &requested);
    desk.offer(requested.file.clone());
    let (view, events) = capture(|| {
        let asking = ask(&mut desk, pick_exchange());
        let chosen = asking.put_to(&desk.dialogs);
        desk.controller.resume(asking, chosen)
    });
    assert!(matches!(view.screen, Screen::Preview { .. }));
    let ids: BTreeSet<_> = events
        .iter()
        .filter(|event| event["operation"] == "choose_exchange")
        .map(|event| event["correlation_id"].to_string())
        .collect();
    assert_eq!(ids.len(), 1, "{events:?}");
    assert_eq!(named(&events, "exchange.opened").len(), 1);
}

/// La respuesta a una pregunta que otra acción ya retiró no vale para la
/// pregunta nueva: se descarta, y la nueva sigue esperando la suya.
#[test]
fn late_answer_to_a_withdrawn_question_is_not_taken_for_the_new_one() {
    let mut desk = Desk::unlocked(DesktopMode::Source);
    let first = ask(&mut desk, pick_transcript());
    let second = ask(&mut desk, pick_exchange());
    assert!(!desk.controller.awaits(&first));
    assert!(desk.controller.awaits(&second));
    let transcript = "21/12/26, 9:15 - Persona ficticia: uno\n";
    let chosen = desk.write("conversacion.txt", transcript.as_bytes());
    let late = desk.controller.resume(first, Some(chosen));
    assert_eq!(late.error, None);
    assert!(matches!(late.screen, Screen::Cases { .. }));
    assert!(desk.controller.awaits(&second));
    let (answered, events) = capture(|| desk.controller.resume(second, None));
    assert_eq!(answered.error, None);
    assert_eq!(named(&events, "exchange.dialog_cancelled").len(), 1);
}
