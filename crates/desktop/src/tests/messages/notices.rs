//! El aviso de bloqueo solo aparece cuando se cerró un almacén.
use super::*;

#[test]
fn notice_is_absent_on_the_first_start() {
    let mut desk = Desk::memory();
    assert_eq!(desk.controller.view().notice, None);
}
/// Primer arranque: elegir modo no cierra ningún almacén, así que no hay
/// aviso de bloqueo.
#[test]
fn notice_of_a_lock_is_absent_when_choosing_a_mode_closes_nothing() {
    let mut desk = Desk::memory();
    let mode = DesktopMode::Source;
    let chosen = desk.run(Action::SelectMode(SelectMode { mode }));
    assert!(matches!(chosen.screen, Screen::Unlock { exists: false }));
    assert_eq!(chosen.notice, None);
}
/// Bloquear, volver al inicio o cambiar de modo sin nada abierto: tampoco.
#[test]
fn notice_of_a_lock_is_absent_with_nothing_open() {
    let mut desk = Desk::memory();
    let mode = DesktopMode::Source;
    desk.run(Action::SelectMode(SelectMode { mode }));
    assert_eq!(desk.run(Action::Lock {}).notice, None);
    assert_eq!(desk.run(Action::Home {}).notice, None);
}
#[test]
fn notice_of_an_open_store_follows_the_unlock() {
    let mut desk = Desk::unlocked(DesktopMode::Source);
    assert_eq!(desk.controller.view().notice, Some(Notice::VaultOpen));
}
/// Con un almacén abierto, bloquear sí lo dice.
#[test]
fn notice_of_a_lock_appears_when_a_store_was_open() {
    let mut desk = Desk::unlocked(DesktopMode::Source);
    assert_eq!(desk.run(Action::Lock {}).notice, Some(Notice::Locked));
}
/// El aviso no sobrevive a la siguiente acción que no cierra nada.
#[test]
fn notice_of_a_lock_does_not_survive_the_next_action() {
    let mut desk = Desk::unlocked(DesktopMode::Source);
    desk.run(Action::Lock {});
    assert_eq!(desk.run(Action::Home {}).notice, None);
}

#[test]
fn notice_of_the_demo_follows_its_start() {
    let mut desk = Desk::memory();
    assert_eq!(desk.run(open_demo()).notice, Some(Notice::DemoStarted));
}
/// Abrir el ejemplo con un almacén abierto lo cierra y descarta el trabajo a
/// medias: el aviso que queda es el del cierre, que es el que lo dice.
#[test]
fn notice_of_a_lock_is_not_hidden_by_the_demo_that_closed_the_store() {
    let mut desk = Desk::unlocked(DesktopMode::Source);
    desk.draft_of(&["Mensaje ficticio"]);
    let started = desk.run(open_demo());
    assert!(started.locked && matches!(started.screen, Screen::Demo { .. }));
    assert!(!probe::has_draft(&desk.controller));
    assert_eq!(started.notice, Some(Notice::Locked));
}
/// Salir del ejemplo ficticio, que no usa almacén, no anuncia un bloqueo.
#[test]
fn notice_of_a_lock_does_not_follow_the_demo() {
    let mut desk = Desk::memory();
    desk.run(open_demo());
    assert_eq!(desk.run(Action::Home {}).notice, None);
}

/// Bloqueo desde fuera (inactividad, suspensión): mismo criterio.
#[test]
fn notice_of_an_external_lock_is_absent_with_nothing_open() {
    let mut desk = Desk::memory();
    desk.controller.lock();
    assert_eq!(desk.controller.view().notice, None);
}
#[test]
fn notice_of_an_external_lock_appears_when_a_store_was_open() {
    let mut desk = Desk::unlocked(DesktopMode::Viewer);
    desk.controller.lock();
    assert_eq!(desk.controller.view().notice, Some(Notice::Locked));
}
/// El adaptador repite el bloqueo desde varios hilos: la segunda llamada no
/// se lleva el aviso de la primera.
#[test]
fn notice_of_an_external_lock_survives_a_repeated_lock() {
    let mut desk = Desk::unlocked(DesktopMode::Viewer);
    desk.controller.lock();
    desk.controller.lock();
    assert_eq!(desk.controller.view().notice, Some(Notice::Locked));
}
/// Sin almacén abierto no hay nada que revocar: el ejemplo ficticio, que no
/// usa ninguno, sigue en pantalla.
#[test]
fn external_lock_with_nothing_open_keeps_the_demo() {
    let mut desk = Desk::memory();
    let started = desk.run(open_demo());
    desk.controller.lock();
    let view = desk.controller.view();
    assert!(probe::has_demo(&desk.controller));
    assert!(matches!(view.screen, Screen::Demo { .. }));
    assert_eq!(view.notice, started.notice);
}
