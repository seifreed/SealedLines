//! Sondeo silencioso y bloqueos automáticos o redundantes.
use super::*;

#[test]
fn diag_polling_is_silent_at_info_level() {
    let mut desk = Desk::memory();
    let config = Config {
        level: LevelFilter::INFO,
        format: Format::Json,
        burst: u32::MAX,
        ..Config::default()
    };
    let poll = |desk: &mut Desk| {
        capture_lines(&config, || {
            for _ in 0..50 {
                assert!(desk.attempt(Action::Status {}).error.is_none());
                desk.controller.view();
                desk.attempt(Action::Interact {});
            }
            // El adaptador bloquea de forma redundante desde varios hilos.
            if !probe::is_open(&desk.controller) {
                desk.controller.lock();
                desk.controller.lock();
            }
        })
        .1
    };
    assert_eq!(poll(&mut desk), "", "bloqueado");
    desk.unlock(DesktopMode::Source);
    assert_eq!(poll(&mut desk), "", "desbloqueado");
    // Las imágenes de la cámara llegan varias veces por segundo: tampoco
    // dejan líneas, ni siquiera cuando no contienen un código.
    desk.attempt(Action::ScanStart {});
    let ((), lines) = capture_lines(&config, || {
        for _ in 0..50 {
            assert!(desk.attempt(blank_frame()).error.is_none());
        }
    });
    assert_eq!(lines, "", "lector");
    desk.attempt(Action::ScanCancel {});
    // A nivel TRACE el sondeo sí deja su operación, para depurar.
    let (_, events) = capture(|| desk.attempt(Action::Status {}));
    let done = named(&events, "operation.completed");
    assert_eq!(done.len(), 1);
    assert_eq!(done[0]["operation"], "status");
    assert_eq!(done[0]["level"], "TRACE");
    // Una acción real sí aparece a nivel INFO, una sola vez.
    let ((), lines) = capture_lines(&config, || {
        desk.attempt(Action::List(List { page: 0 }));
    });
    assert_eq!(lines.lines().count(), 1, "{lines}");
    assert!(lines.contains(r#""operation":"list""#) && lines.contains(r#""level":"INFO""#));
}

#[test]
fn diag_auto_lock_and_redundant_lock_events() {
    let mut desk = Desk::memory();
    // Inactividad detectada por el hilo de vigilancia (`view`).
    desk.unlock(DesktopMode::Source);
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
    // El reloj retrocede: se detecta dentro de una acción y es un aviso.
    desk.unlock(DesktopMode::Viewer);
    clock().turn_back(Duration::from_secs(3600));
    let (view, events) = capture(|| desk.attempt(Action::Status {}));
    assert!(view.locked && view.error.is_none());
    let auto = named(&events, "session.auto_lock");
    assert_eq!(auto.len(), 1);
    assert_eq!(auto[0]["reason"], "clock");
    assert_eq!(auto[0]["level"], "WARN");
    assert_eq!(auto[0]["operation"], "status");
    assert_eq!(named(&events, "vault.lock")[0]["mode"], "viewer");
    // Bloqueo pedido por el usuario: transición sin bloqueo automático.
    desk.unlock(DesktopMode::Viewer);
    let (_, events) = capture(|| desk.attempt(Action::Lock {}));
    assert_eq!(named(&events, "vault.lock").len(), 1);
    assert!(named(&events, "session.auto_lock").is_empty());
    let (_, events) = capture(|| desk.attempt(Action::Lock {}));
    assert!(named(&events, "vault.lock").is_empty());
}
