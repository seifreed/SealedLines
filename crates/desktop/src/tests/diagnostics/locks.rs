//! Bloqueos automáticos, pedidos y redundantes: qué evento deja cada uno.
use super::*;

/// Inactividad detectada por el hilo de vigilancia (`view`): un único
/// bloqueo automático y un único cierre, por mucho que se repita.
#[test]
fn diag_idle_lock_is_one_auto_lock_and_one_vault_lock() {
    let mut desk = Desk::unlocked(DesktopMode::Source);
    elapse(Duration::from_secs(301));
    let (view, events) = capture(|| {
        let view = desk.controller.view();
        desk.controller.view();
        desk.controller.lock();
        view
    });
    assert!(view.locked);
    let auto = named(&events, "session.auto_lock");
    assert_eq!(auto.len(), 1);
    assert_eq!(auto[0]["reason"], "idle");
    assert_eq!(auto[0]["level"], "INFO");
    let lock = named(&events, "vault.lock");
    assert_eq!(lock.len(), 1, "solo cuando había un almacén abierto");
    assert_eq!(lock[0]["mode"], "source");
    assert_eq!(lock[0]["level"], "DEBUG");
}
/// El reloj retrocede: se detecta dentro de una acción y es un aviso.
#[test]
fn diag_clock_going_backwards_is_a_warning_inside_the_action() {
    let mut desk = Desk::unlocked(DesktopMode::Viewer);
    clock().turn_back(Duration::from_secs(3600));
    let (view, events) = capture(|| desk.attempt(Action::Status {}));
    assert!(view.locked && view.error.is_none());
    let auto = named(&events, "session.auto_lock");
    assert_eq!(auto.len(), 1);
    assert_eq!(auto[0]["reason"], "clock");
    assert_eq!(auto[0]["level"], "WARN");
    assert_eq!(auto[0]["operation"], "status");
    assert_eq!(named(&events, "vault.lock")[0]["mode"], "viewer");
}
/// Bloqueo pedido por el usuario: transición sin bloqueo automático.
#[test]
fn diag_requested_lock_is_a_vault_lock_without_auto_lock() {
    let mut desk = Desk::unlocked(DesktopMode::Viewer);
    let (_, events) = capture(|| desk.attempt(Action::Lock {}));
    assert_eq!(named(&events, "vault.lock").len(), 1);
    assert!(named(&events, "session.auto_lock").is_empty());
}
#[test]
fn diag_redundant_lock_records_no_vault_lock() {
    let mut desk = Desk::unlocked(DesktopMode::Viewer);
    desk.attempt(Action::Lock {});
    let (_, events) = capture(|| desk.attempt(Action::Lock {}));
    assert!(named(&events, "vault.lock").is_empty());
}
