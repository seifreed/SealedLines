//! El controlador sobre dobles en memoria: caducidad del tique y bloqueo por
//! inactividad con un reloj falso, sin disco ni SQLCipher.
use super::*;
use sealedlines_app::{
    Mode as StoreMode,
    ports::{CaseIndex as _, StoreGate as _},
    test_support::{MemoryFiles, MemoryGate},
};

/// Modo fuente con el almacén abierto y un borrador listo, todo en memoria:
/// ni los almacenes ni los archivos tocan el disco.
fn drafted() -> (Desk, MemoryGate) {
    let gate = MemoryGate::default();
    let files = MemoryFiles::default();
    let mut desk = Desk::with(Box::new(gate.clone()), Box::new(files.clone()));
    desk.unlock(DesktopMode::Source);
    // La persona importa una conversación de un mensaje y acepta el tramo.
    let chat = PathBuf::from("/intercambio/chat.txt");
    files
        .write_new(
            &chat,
            "21/12/26, 9:15 - Iris: Mensaje ficticio\n".as_bytes(),
        )
        .unwrap();
    desk.offer(chat);
    desk.run(pick_transcript());
    desk.run(Action::PrepareRange(PrepareRange { start: 1, end: 1 }));
    desk.run(Action::AcceptRange(AcceptRange {
        boundaries: true,
        participants: true,
        warnings: true,
    }));
    (desk, gate)
}
fn review(desk: &mut Desk) -> String {
    preview_id(desk.run(Action::PreviewInitial(PreviewInitial {
        label: "Destino ficticio".into(),
        slots: vec![1],
    })))
}
fn commit(desk: &mut Desk, preview_id: String) -> View {
    desk.attempt(Action::Commit(Commit {
        preview_id,
        confirm_all: true,
        codes: true,
        file: None,
    }))
}

#[test]
fn port_ticket_expires_with_the_clock() {
    let (mut desk, _) = drafted();
    let id = review(&mut desk);
    elapse(Duration::from_secs(120));
    let view = commit(&mut desk, id);
    assert_eq!(view.error_code, Some("UI_TICKET"));
    assert!(!view.locked);
}

#[test]
fn port_expired_ticket_saves_nothing() {
    let (mut desk, gate) = drafted();
    let id = review(&mut desk);
    elapse(Duration::from_secs(120));
    commit(&mut desk, id);
    let store = gate.store(StoreMode::Source).unwrap();
    assert!(store.list_cases(0).unwrap().is_empty());
}

/// Revisada de nuevo y decidida a tiempo, la entrega se reserva.
#[test]
fn port_ticket_decided_in_time_reserves_the_delivery() {
    let (mut desk, gate) = drafted();
    let id = review(&mut desk);
    elapse(Duration::from_secs(120));
    commit(&mut desk, id);
    let store = gate.store(StoreMode::Source).unwrap();
    let id = review(&mut desk);
    elapse(Duration::from_secs(119));
    let view = commit(&mut desk, id);
    assert!(view.error.is_none(), "{:?}", view.error);
    assert!(matches!(view.screen, Screen::Codes { .. }));
    assert_eq!(store.list_cases(0).unwrap().len(), 1);
}

#[test]
fn port_session_stays_open_just_before_the_idle_limit() {
    let (mut desk, _) = drafted();
    elapse(Duration::from_secs(299));
    assert!(!desk.controller.view().locked);
}

/// El sondeo no cuenta como actividad: al cumplirse el plazo se bloquea.
#[test]
fn port_idle_session_locks_and_drops_the_draft() {
    let (mut desk, _) = drafted();
    elapse(Duration::from_secs(299));
    elapse(Duration::from_secs(1));
    let view = desk.attempt(Action::Status {});
    assert!(view.locked);
    assert!(!probe::has_draft(&desk.controller));
    assert!(matches!(view.screen, Screen::Unlock { exists: true }));
}

#[test]
fn port_idle_lock_keeps_the_store() {
    let (mut desk, gate) = drafted();
    elapse(Duration::from_secs(300));
    desk.attempt(Action::Status {});
    assert!(gate.exists(StoreMode::Source));
}

#[test]
fn port_wall_clock_going_backwards_locks_the_session() {
    let (mut desk, _) = drafted();
    clock().turn_back(Duration::from_secs(3600));
    let view = desk.attempt(Action::Status {});
    assert!(view.locked);
    assert!(!probe::is_open(&desk.controller));
}

/// Sin vigilancia de sesión el núcleo no abre el almacén, y lo dice como un
/// motivo más de la vista.
#[test]
fn port_store_is_not_opened_without_a_session_watch() {
    let mut desk = Desk::memory();
    desk.run(Action::SelectMode(SelectMode {
        mode: DesktopMode::Source,
    }));
    watch().set(false);
    let view = desk.attempt(Action::Unlock(Unlock {
        phrase: secret(PHRASE),
        confirmation: Some(secret(PHRASE)),
    }));
    watch().set(true);
    assert_eq!(view.error, Some(Refusal::MonitorUnavailable));
    assert_eq!(view.error_code, Some("UI_MONITOR"));
    assert!(view.locked);
}

/// Una vista que ya no vale se rechaza antes de preguntar dónde guardar: el
/// diálogo no llega a abrirse.
#[test]
fn port_stale_ticket_is_refused_before_the_save_dialog_opens() {
    let (mut desk, _) = drafted();
    let id = review(&mut desk);
    elapse(Duration::from_secs(120));
    desk.save_to(PathBuf::from("/intercambio/tarde.slines"));
    let view = desk.attempt(Action::Commit(Commit {
        preview_id: id,
        confirm_all: true,
        codes: false,
        file: None,
    }));
    assert_eq!(view.error_code, Some("UI_TICKET"));
    assert_eq!(desk.dialogs.save.borrow().len(), 1);
}

/// Diálogo de guardar que la persona tarda en contestar más de lo que vale
/// la vista de consentimiento.
struct SlowDialog;
impl Dialogs for SlowDialog {
    fn open(&self, _: FileKind, _: &DialogLabel) -> Option<PathBuf> {
        None
    }
    fn save(&self, _: Option<&str>) -> Option<PathBuf> {
        elapse(Duration::from_secs(120));
        Some(PathBuf::from("/intercambio/tarde.slines"))
    }
}

/// La vista valía al abrir el diálogo y caducó mientras la persona elegía
/// dónde guardar: no se emite nada y hay que revisarla de nuevo.
#[test]
fn port_ticket_that_expires_while_the_save_dialog_is_open_saves_nothing() {
    let (mut desk, gate) = drafted();
    let id = review(&mut desk);
    let (view, events) = capture(|| {
        desk.controller.dispatch(
            Action::Commit(Commit {
                preview_id: id,
                confirm_all: true,
                codes: false,
                file: None,
            }),
            &SlowDialog,
        )
    });
    assert_eq!(view.error, Some(Refusal::ReviewSelection));
    assert_eq!(view.error_code, Some("UI_TICKET"));
    assert_eq!(
        named(&events, "consent.ticket_rejected")[0]["reason"],
        "expired"
    );
    let store = gate.store(StoreMode::Source).unwrap();
    assert!(store.list_cases(0).unwrap().is_empty());
    assert!(probe::has_draft(&desk.controller));
}

/// Diálogo de guardar que la persona cierra sin elegir cuando la vista ya
/// no vale.
struct LateCancel;
impl Dialogs for LateCancel {
    fn open(&self, _: FileKind, _: &DialogLabel) -> Option<PathBuf> {
        None
    }
    fn save(&self, _: Option<&str>) -> Option<PathBuf> {
        elapse(Duration::from_secs(120));
        None
    }
}

/// Cerrar el diálogo sin elegir es una cancelación aunque la vista haya
/// caducado entre tanto: se dice eso, no que haya que revisarla.
#[test]
fn port_cancelled_save_dialog_is_a_cancellation_even_after_the_view_expires() {
    let (mut desk, _gate) = drafted();
    let id = review(&mut desk);
    let commit = Action::Commit(Commit {
        preview_id: id,
        confirm_all: true,
        codes: false,
        file: None,
    });
    let view = desk.controller.dispatch(commit, &LateCancel);
    assert_eq!(view.error, None);
    assert_eq!(view.notice, Some(Notice::ExportCancelled));
    assert!(probe::has_draft(&desk.controller));
}

/// Un nombre de archivo propuesto puede llevar puntos dentro y letras de
/// varios bytes hasta su límite de letras; no puede empezar por punto.
#[test]
fn port_output_name_counts_letters_and_only_refuses_a_leading_dot() {
    let named = |text: &str| OutputName::try_from(text.to_owned()).is_ok();
    assert!(named("recibo.de.marzo.slines"));
    assert!(!named(".oculto"));
    assert!(named(&"ñ".repeat(64)));
    assert!(!named(&"ñ".repeat(65)));
}

/// La vista de una petición no sirve para emitir: se rechaza sin abrir el
/// diálogo de guardar y queda gastada.
#[test]
fn port_ticket_of_another_kind_is_refused_before_the_save_dialog_opens() {
    let (mut desk, _) = drafted();
    let id = review(&mut desk);
    desk.save_to(PathBuf::from("/intercambio/otra.slines"));
    let view = desk.attempt(Action::Decide(Decide {
        preview_id: id.clone(),
        approve: true,
        confirm_all: true,
        codes: false,
        file: None,
    }));
    assert_eq!(view.error, Some(Refusal::ReviewRequest));
    assert_eq!(desk.dialogs.save.borrow().len(), 1);
    assert_eq!(commit(&mut desk, id).error_code, Some("UI_TICKET"));
}

/// El cruce inverso: la vista de una petición no sirve para emitir. Se
/// rechaza sin abrir el diálogo de guardar, queda gastada y la persona
/// vuelve a su expediente, sin que la fuente haya emitido nada.
#[test]
fn port_ticket_of_a_request_is_refused_for_emitting_before_the_save_dialog_opens() {
    let (mut desk, requested) = Desk::with_request();
    desk.unlock(DesktopMode::Source);
    desk.offer(requested.file.clone());
    let id = preview_id(desk.run(pick_exchange()));
    desk.save_to(PathBuf::from("/intercambio/otra.slines"));
    let view = desk.attempt(Action::Commit(Commit {
        preview_id: id.clone(),
        confirm_all: true,
        codes: false,
        file: None,
    }));
    assert_eq!(view.error, Some(Refusal::WrongPreview));
    assert_eq!(view.error_code, Some("UI_TICKET"));
    assert_eq!(desk.dialogs.save.borrow().len(), 1);
    assert_eq!(case_of(view).operations.len(), 1);
    let again = desk.attempt(Action::Decide(Decide {
        preview_id: id,
        approve: true,
        confirm_all: false,
        codes: true,
        file: None,
    }));
    assert_eq!(again.error, Some(Refusal::ReviewSelection));
}

/// Y en el lector: la vista de una salida que se repite no sirve para
/// incorporar una entrega. Se rechaza, queda gastada y el expediente sigue
/// como estaba.
#[test]
fn port_ticket_of_an_export_is_refused_for_accepting_a_delivery() {
    let (mut desk, requested) = Desk::with_request();
    let case = desk.open(DesktopMode::Viewer, &requested);
    let operation = case.operations[0].name.clone();
    let id = preview_id(desk.run(Action::Retry(Retry { operation })));
    let accept = |preview_id: String| Action::AcceptDelivery(AcceptDelivery { preview_id });
    let view = desk.attempt(accept(id.clone()));
    assert_eq!(view.error, Some(Refusal::ReviewDelivery));
    assert_eq!(view.error_code, Some("UI_TICKET"));
    let back = case_of(view);
    assert_eq!(back.receipt_id, requested.receipt_id);
    assert!(back.new_positions.is_empty());
    assert_eq!(request_states(&back), request_states(&case));
    let again = desk.attempt(accept(id));
    assert_eq!(again.error, Some(Refusal::ReviewSelection));
}

/// Cancelar el diálogo de guardar la entrega inicial devuelve al borrador,
/// que sigue en memoria: se puede revisar y emitir sin rehacer el tramo.
#[test]
fn port_cancelled_save_of_the_initial_delivery_returns_to_the_draft() {
    let (mut desk, gate) = drafted();
    let id = review(&mut desk);
    let cancelled = desk.run(Action::Commit(Commit {
        preview_id: id,
        confirm_all: true,
        codes: false,
        file: None,
    }));
    assert_eq!(cancelled.notice, Some(Notice::ExportCancelled));
    let Screen::Draft { lines } = &cancelled.screen else {
        panic!("Pantalla del borrador")
    };
    assert_eq!(revealed(lines), [1]);
    let store = gate.store(StoreMode::Source).unwrap();
    assert!(store.list_cases(0).unwrap().is_empty());
    // Desde ahí se revisa de nuevo y se emite.
    let id = review(&mut desk);
    assert!(matches!(commit(&mut desk, id).screen, Screen::Codes { .. }));
}
