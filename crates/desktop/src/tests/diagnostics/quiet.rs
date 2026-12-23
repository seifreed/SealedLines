//! Sondeo silencioso: lo que llega varias veces por segundo no deja líneas.
use super::*;

/// Registro como en producción: a partir de INFO, en JSON y sin límite de ráfaga.
fn info_log() -> Config {
    Config {
        level: LevelFilter::INFO,
        format: Format::Json,
        burst: u32::MAX,
        ..Config::default()
    }
}
/// Cincuenta rondas de sondeo. Devuelve las líneas que dejaron.
fn poll(desk: &mut Desk) -> String {
    capture_lines(&info_log(), || {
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
}

#[test]
fn diag_polling_while_locked_is_silent_at_info_level() {
    let mut desk = Desk::memory();
    assert_eq!(poll(&mut desk), "", "bloqueado");
}
#[test]
fn diag_polling_while_unlocked_is_silent_at_info_level() {
    let mut desk = Desk::unlocked(DesktopMode::Source);
    assert_eq!(poll(&mut desk), "", "desbloqueado");
}
/// Las imágenes de la cámara llegan varias veces por segundo: tampoco dejan
/// líneas, ni siquiera cuando no contienen un código.
#[test]
fn diag_camera_images_are_silent_at_info_level() {
    let mut desk = Desk::unlocked(DesktopMode::Source);
    desk.attempt(Action::ScanStart {});
    let ((), lines) = capture_lines(&info_log(), || {
        for _ in 0..50 {
            assert!(desk.attempt(blank_frame()).error.is_none());
        }
    });
    assert_eq!(lines, "", "lector");
}
/// A nivel TRACE el sondeo sí deja su operación, para depurar.
#[test]
fn diag_polling_is_one_operation_at_trace_level() {
    let mut desk = Desk::unlocked(DesktopMode::Source);
    let (_, events) = capture(|| desk.attempt(Action::Status {}));
    let done = named(&events, "operation.completed");
    assert_eq!(done.len(), 1);
    assert_eq!(done[0]["operation"], "status");
    assert_eq!(done[0]["level"], "TRACE");
}
/// Una acción real sí aparece a nivel INFO, una sola vez.
#[test]
fn diag_real_action_is_one_line_at_info_level() {
    let mut desk = Desk::unlocked(DesktopMode::Source);
    let ((), lines) = capture_lines(&info_log(), || {
        desk.attempt(Action::List(List { page: 0 }));
    });
    assert_eq!(lines.lines().count(), 1, "{lines}");
    assert!(lines.contains(r#""operation":"list""#) && lines.contains(r#""level":"INFO""#));
}
