//! Ciclo de vida del lector de códigos: cuándo se abre y qué lo cierra.
use super::*;

/// Lector de códigos recién abierto por el lector de la conversación.
fn scanning() -> Desk {
    let mut desk = Desk::unlocked(DesktopMode::Viewer);
    desk.run(Action::ScanStart {});
    desk
}

#[test]
fn qr_reader_does_not_open_while_locked() {
    let mut desk = Desk::memory();
    assert!(desk.attempt(Action::ScanStart {}).error.is_some());
    assert!(!probe::is_scanning(&desk.controller));
}
#[test]
fn qr_reader_opens_with_nothing_received() {
    let mut desk = Desk::unlocked(DesktopMode::Viewer);
    let view = desk.run(Action::ScanStart {});
    assert!(matches!(
        view.screen,
        Screen::Scan {
            received: 0,
            total: 0
        }
    ));
}
/// Cancelar vuelve a la lista y suelta el lector.
#[test]
fn qr_reader_cancelled_returns_to_the_list_and_closes() {
    let mut desk = scanning();
    let view = desk.run(Action::ScanCancel {});
    assert!(matches!(view.screen, Screen::Cases { .. }));
    assert!(!probe::is_scanning(&desk.controller));
}
/// Una imagen tardía no reabre nada ni cambia de pantalla.
#[test]
fn qr_image_after_cancelling_reopens_nothing() {
    let mut desk = scanning();
    desk.run(Action::ScanCancel {});
    let late = desk.attempt(blank_frame());
    assert!(late.error.is_some());
    assert!(matches!(late.screen, Screen::Cases { .. }));
}
#[test]
fn qr_reader_closes_on_any_other_action() {
    let mut desk = scanning();
    desk.run(Action::List(List { page: 0 }));
    assert!(!probe::is_scanning(&desk.controller));
}
/// También cuando la acción no cambia de pantalla por sí misma: un diálogo
/// de archivo cancelado no deja el lector a medias.
#[test]
fn qr_reader_closes_when_a_file_dialog_is_cancelled() {
    let mut desk = scanning();
    let view = desk.run(Action::ChooseExchange {});
    assert!(matches!(view.screen, Screen::Cases { .. }));
    assert!(!probe::is_scanning(&desk.controller));
}
#[test]
fn qr_reader_closes_on_lock() {
    let mut desk = scanning();
    desk.run(Action::Lock {});
    assert!(!probe::is_scanning(&desk.controller));
}
#[test]
fn qr_image_after_locking_is_refused_until_unlocked() {
    let mut desk = scanning();
    desk.run(Action::Lock {});
    let locked = desk.attempt(blank_frame());
    assert_eq!(locked.error, Some(Refusal::UnlockFirst));
    assert!(matches!(locked.screen, Screen::Unlock { .. }));
}
/// Las imágenes de la cámara no aplazan el bloqueo por inactividad.
#[test]
fn qr_camera_images_do_not_postpone_the_idle_lock() {
    let mut desk = scanning();
    elapse(Duration::from_secs(299));
    desk.run(blank_frame());
    elapse(Duration::from_secs(2));
    assert!(desk.attempt(blank_frame()).locked);
    assert!(!probe::is_scanning(&desk.controller));
}
/// Imágenes con forma inválida: código estable y lector intacto.
#[test]
fn qr_reader_survives_malformed_images() {
    let mut desk = scanning();
    for (width, height, luma) in [
        (64, 64, "no es base64".to_owned()),
        (64, 65, "AAAA".to_owned()),
        (0, 0, String::new()),
        (64, 64, "A".repeat(2_000_000)),
    ] {
        let view = desk.attempt(Action::ScanFrame(ScanFrame {
            width,
            height,
            luma,
        }));
        assert_eq!(view.error, Some(Refusal::CodesImage));
        assert!(matches!(view.screen, Screen::Scan { .. }));
    }
    assert!(probe::is_scanning(&desk.controller));
}
