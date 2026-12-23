//! El controlador sobre dobles en memoria: caducidad del tique y bloqueo por
//! inactividad con un reloj falso, sin disco ni SQLCipher.
use super::*;
use sealedlines_app::{
    Mode as StoreMode,
    ports::CaseStore as _,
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
    desk.run(Action::Import {});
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
    }))
}

#[test]
fn port_ticket_expires_with_the_clock_and_nothing_is_saved() {
    let (mut desk, gate) = drafted();
    let id = review(&mut desk);
    elapse(Duration::from_secs(120));
    let view = commit(&mut desk, id);
    assert_eq!(view.error_code, Some("UI_TICKET"));
    assert!(!view.locked);
    let store = gate.store(StoreMode::Source).unwrap();
    assert!(store.list_cases(0).unwrap().is_empty());
    // Revisada de nuevo y decidida a tiempo, la entrega se reserva.
    let id = review(&mut desk);
    elapse(Duration::from_secs(119));
    let view = commit(&mut desk, id);
    assert!(view.error.is_none(), "{:?}", view.error);
    assert!(matches!(view.screen, Screen::Codes { .. }));
    assert_eq!(store.list_cases(0).unwrap().len(), 1);
}

#[test]
fn port_idle_session_locks_and_keeps_the_store() {
    let (mut desk, gate) = drafted();
    elapse(Duration::from_secs(299));
    assert!(!desk.controller.view().locked);
    // El sondeo no cuenta como actividad: un segundo más y se bloquea.
    elapse(Duration::from_secs(1));
    let view = desk.attempt(Action::Status {});
    assert!(view.locked);
    assert!(!probe::has_draft(&desk.controller));
    assert!(matches!(view.screen, Screen::Unlock { exists: true }));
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
