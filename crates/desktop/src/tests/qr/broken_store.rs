//! Con el lector abierto y un almacén que deja de responder, las acciones
//! que cierran o borran se ejecutan igual: ninguna depende de volver a leer.
use super::*;
use sealedlines_app::{Mode as StoreMode, ports::StoreGate as _};

/// Lector abierto sobre un almacén del lector cuyas lecturas fallan desde
/// ahora, como si se hubiera dañado bajo la sesión.
fn scanning_over_a_broken_store() -> (Desk, MemoryGate) {
    let gate = MemoryGate::default();
    let mut desk = Desk::over(Box::new(gate.clone()));
    desk.unlock(DesktopMode::Viewer);
    desk.run(Action::ScanStart {});
    gate.store(StoreMode::Viewer).unwrap().refuse_reads(true);
    (desk, gate)
}

#[test]
fn qr_lock_closes_the_store_even_if_it_cannot_be_read() {
    let (mut desk, _) = scanning_over_a_broken_store();
    let view = desk.run(Action::Lock {});
    assert!(view.locked);
    assert!(matches!(view.screen, Screen::Unlock { exists: true }));
    assert!(!probe::is_open(&desk.controller));
    assert!(!probe::is_scanning(&desk.controller));
}

#[test]
fn qr_home_closes_the_store_even_if_it_cannot_be_read() {
    let (mut desk, _) = scanning_over_a_broken_store();
    let view = desk.run(Action::Home {});
    assert!(view.locked);
    assert!(matches!(view.screen, Screen::Home {}));
    assert!(!probe::is_open(&desk.controller));
}

#[test]
fn qr_choosing_a_mode_closes_the_store_even_if_it_cannot_be_read() {
    let (mut desk, _) = scanning_over_a_broken_store();
    let view = desk.run(Action::SelectMode(SelectMode {
        mode: DesktopMode::Source,
    }));
    assert!(view.locked);
    assert!(matches!(view.screen, Screen::Unlock { exists: false }));
    assert!(!probe::is_open(&desk.controller));
}

#[test]
fn qr_demo_closes_the_store_even_if_it_cannot_be_read() {
    let (mut desk, _) = scanning_over_a_broken_store();
    let view = desk.run(Action::Demo {});
    assert!(view.locked);
    assert!(matches!(view.screen, Screen::Demo { .. }));
    assert!(!probe::is_open(&desk.controller));
}

/// El borrado de pánico no pregunta nada al almacén que va a destruir.
#[test]
fn qr_panic_wipes_even_if_the_store_cannot_be_read() {
    let (mut desk, gate) = scanning_over_a_broken_store();
    let view = desk.run(Action::Panic(Panic {
        scope: WipeScope::All,
        confirmed: true,
    }));
    assert!(view.locked);
    assert!(matches!(view.screen, Screen::Home {}));
    assert!(!gate.exists(StoreMode::Viewer));
    assert!(!probe::is_open(&desk.controller));
}

/// Cancelar el lector tampoco lee: vuelve a la pantalla que tapaba.
#[test]
fn qr_cancelling_returns_to_the_screen_behind_without_reading() {
    let (mut desk, _) = scanning_over_a_broken_store();
    let view = desk.run(Action::ScanCancel {});
    assert!(matches!(view.screen, Screen::Cases { .. }));
    assert!(!probe::is_scanning(&desk.controller));
}

/// Una acción cualquiera se ejecuta, y falla o no por lo que ella hace: aquí
/// un diálogo cancelado, que no toca el almacén.
#[test]
fn qr_other_actions_still_run_over_a_store_that_cannot_be_read() {
    let (mut desk, _) = scanning_over_a_broken_store();
    let view = desk.run(pick_exchange());
    assert!(matches!(view.screen, Screen::Cases { .. }));
    assert!(!probe::is_scanning(&desk.controller));
    assert_eq!(desk.dialogs.filters.borrow().len(), 1);
}
