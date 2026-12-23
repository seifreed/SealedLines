//! El controlador sobre dobles en memoria: caducidad del tique y bloqueo por
//! inactividad con un reloj falso, sin disco ni SQLCipher.
use super::*;
use sealedlines_app::{
    Mode as StoreMode,
    ports::{Cases as _, ExchangeFiles as _, StoreGate as _},
    test_support::{FakeClock, MemoryFiles, MemoryGate},
};

/// Controlador en modo fuente con el almacén abierto y un borrador listo.
fn drafted() -> (Controller, FakeClock, MemoryGate, Dialog) {
    let clock = FakeClock::new();
    let gate = MemoryGate::default();
    let files = MemoryFiles::default();
    let mut c = Controller::new(Adapters {
        gate: Box::new(gate.clone()),
        files: Box::new(files.clone()),
        clock: Box::new(clock.clone()),
    });
    let d = dialogs();
    unlock(&mut c, DesktopMode::Source, &d);
    // La persona importa una conversación de un mensaje y acepta el tramo.
    let chat = PathBuf::from("/intercambio/chat.txt");
    files
        .write_new(
            &chat,
            "21/12/26, 9:15 - Iris: Mensaje ficticio\n".as_bytes(),
        )
        .unwrap();
    d.open.borrow_mut().push_back(chat);
    run(&mut c, Action::Import {}, &d);
    run(
        &mut c,
        Action::PrepareRange(PrepareRange { start: 1, end: 1 }),
        &d,
    );
    run(
        &mut c,
        Action::AcceptRange(AcceptRange {
            boundaries: true,
            participants: true,
            warnings: true,
        }),
        &d,
    );
    (c, clock, gate, d)
}
fn review(c: &mut Controller, d: &Dialog) -> String {
    preview_id(run(
        c,
        Action::PreviewInitial(PreviewInitial {
            label: "Destino ficticio".into(),
            slots: vec![1],
        }),
        d,
    ))
}
fn commit(c: &mut Controller, preview_id: String, d: &Dialog) -> View {
    c.dispatch(
        Action::Commit(Commit {
            preview_id,
            confirm_all: true,
            codes: true,
        }),
        d,
    )
}

#[test]
fn port_ticket_expires_with_the_clock_and_nothing_is_saved() {
    let (mut c, clock, gate, d) = drafted();
    let id = review(&mut c, &d);
    clock.advance(Duration::from_secs(120));
    let view = commit(&mut c, id, &d);
    assert_eq!(view.error_code, Some("UI_TICKET"));
    assert!(!view.locked);
    let store = gate.store(StoreMode::Source).unwrap();
    assert!(store.list_cases(0).unwrap().is_empty());
    // Revisada de nuevo y decidida a tiempo, la entrega se reserva.
    let id = review(&mut c, &d);
    clock.advance(Duration::from_secs(119));
    let view = commit(&mut c, id, &d);
    assert!(view.error.is_none(), "{:?}", view.error);
    assert!(matches!(view.screen, Screen::Codes { .. }));
    assert_eq!(store.list_cases(0).unwrap().len(), 1);
}

#[test]
fn port_idle_session_locks_and_keeps_the_store() {
    let (mut c, clock, gate, d) = drafted();
    clock.advance(Duration::from_secs(299));
    assert!(!c.view().locked);
    // El sondeo no cuenta como actividad: un segundo más y se bloquea.
    clock.advance(Duration::from_secs(1));
    let view = c.dispatch(Action::Status {}, &d);
    assert!(view.locked);
    assert!(!probe::has_draft(&c));
    assert!(matches!(view.screen, Screen::Unlock { exists: true }));
    assert!(gate.exists(StoreMode::Source));
}

#[test]
fn port_wall_clock_going_backwards_locks_the_session() {
    let (mut c, clock, _gate, d) = drafted();
    clock.turn_back(Duration::from_secs(3600));
    let view = c.dispatch(Action::Status {}, &d);
    assert!(view.locked);
    assert!(!probe::is_open(&c));
}
