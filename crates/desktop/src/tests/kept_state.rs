//! Una acción que falla no deja la pantalla sin el estado que tiene detrás
//! (auditoría 8, menores 1 y 2).
use super::*;
use sealedlines_app::Mode as StoreMode;

/// Fuente sobre almacenes en memoria, con un expediente recién emitido como
/// códigos y abierto en pantalla.
fn source_with_a_case_open() -> (Desk, MemoryGate) {
    let gate = MemoryGate::default();
    let mut desk = Desk::over(Box::new(gate.clone()));
    desk.unlock(DesktopMode::Source);
    desk.draft_of(&["Mensaje ficticio"]);
    let ticket = preview_id(desk.run(Action::PreviewInitial(PreviewInitial {
        label: "Destino ficticio".into(),
        slots: vec![1],
    })));
    desk.run(Action::Commit(Commit {
        preview_id: ticket,
        confirm_all: true,
        codes: true,
        file: None,
    }));
    let case = desk.run(Action::CodesDone {});
    assert!(matches!(case.screen, Screen::Case { .. }));
    (desk, gate)
}

/// Si la lista no se puede leer, el expediente sigue abierto detrás de la
/// pantalla que lo enseña: lo que la pantalla ofrece sigue funcionando.
#[test]
fn list_that_cannot_be_read_keeps_the_open_case() {
    let (mut desk, gate) = source_with_a_case_open();
    let store = gate.store(StoreMode::Source).unwrap();
    store.refuse_reads(true);
    let refused = desk.attempt(Action::List(List { page: 0 }));
    assert_eq!(refused.error, Some(Refusal::VaultUnopenable));
    assert!(matches!(refused.screen, Screen::Case { .. }));
    store.refuse_reads(false);
    let shared = desk.run(Action::ShareAgain {});
    assert!(matches!(shared.screen, Screen::Draft { .. }));
}

/// Si la lista no se puede leer, descartar no tira el borrador que la
/// pantalla sigue enseñando.
#[test]
fn discard_that_cannot_show_the_list_keeps_the_draft() {
    let gate = MemoryGate::default();
    let mut desk = Desk::over(Box::new(gate.clone()));
    desk.unlock(DesktopMode::Source);
    desk.draft_of(&["Mensaje ficticio"]);
    let store = gate.store(StoreMode::Source).unwrap();
    store.refuse_reads(true);
    let refused = desk.attempt(Action::Discard {});
    assert_eq!(refused.error, Some(Refusal::VaultUnopenable));
    assert!(matches!(refused.screen, Screen::Draft { .. }));
    assert!(probe::has_draft(&desk.controller));
    store.refuse_reads(false);
    let listed = desk.run(Action::Discard {});
    assert!(matches!(listed.screen, Screen::Cases { .. }));
    assert!(!probe::has_draft(&desk.controller));
}

/// Un ejemplo que no arranca deja la pantalla de inicio, que es la que
/// corresponde a una sesión sin modo, y no la de desbloqueo del modo que
/// había.
#[test]
fn demo_that_does_not_start_leaves_the_home_screen_without_a_mode() {
    let mut desk = Desk::unlocked(DesktopMode::Source);
    let refused = desk.attempt(Action::Demo(Demo {
        label: "Ejemplo ficticio".into(),
        other_label: "Otro destinatario ficticio".into(),
        texts: vec!["Un solo mensaje".into()],
    }));
    assert_eq!(refused.error, Some(Refusal::ReviewDraft));
    assert!(refused.mode.is_none());
    assert!(matches!(refused.screen, Screen::Home {}));
    assert!(refused.locked && !probe::has_mode(&desk.controller));
}
