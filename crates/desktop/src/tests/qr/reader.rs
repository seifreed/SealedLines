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
    let refused = desk.attempt(Action::ScanStart {});
    assert_eq!(refused.error, Some(Refusal::UnlockFirst));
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
/// Cancelar dice que se canceló y lo anota, una vez.
#[test]
fn qr_reader_cancelled_says_so_once() {
    let mut desk = scanning();
    let (view, events) = capture(|| desk.run(Action::ScanCancel {}));
    assert_eq!(view.notice, Some(Notice::ScanCancelled));
    assert_eq!(named(&events, "codes.scan_cancelled").len(), 1);
}
/// Sin lector abierto no hay nada que cancelar: la orden, que puede llegar
/// tarde, ni se rechaza ni anuncia una cancelación que no ha ocurrido.
#[test]
fn qr_cancel_without_a_reader_changes_and_says_nothing() {
    let mut desk = Desk::unlocked(DesktopMode::Viewer);
    let before = serde_json::to_value(desk.controller.view()).unwrap();
    let (view, events) = capture(|| desk.run(Action::ScanCancel {}));
    assert_eq!(view.notice, Some(Notice::VaultOpen));
    assert_eq!(serde_json::to_value(&view).unwrap(), before);
    assert!(named(&events, "codes.scan_cancelled").is_empty());
}
/// Una imagen tardía no reabre nada ni cambia de pantalla.
#[test]
fn qr_image_after_cancelling_reopens_nothing() {
    let mut desk = scanning();
    desk.run(Action::ScanCancel {});
    let late = desk.attempt(blank_frame());
    assert_eq!(late.error, Some(Refusal::ReopenScanner));
    assert_eq!(late.error_code, Some("UI_STATE"));
    assert!(matches!(late.screen, Screen::Cases { .. }));
}
/// Sin lector abierto ni se mira la imagen: una que no se puede leer
/// recibe el mismo rechazo que cualquier otra.
#[test]
fn qr_unreadable_image_without_a_reader_is_told_to_reopen_it() {
    let mut desk = Desk::unlocked(DesktopMode::Viewer);
    let late = desk.attempt(Action::ScanFrame(ScanFrame {
        width: 64,
        height: 64,
        luma: "esto no es base64".into(),
    }));
    assert_eq!(late.error, Some(Refusal::ReopenScanner));
    assert_eq!(late.error_code, Some("UI_STATE"));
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
    let view = desk.run(pick_exchange());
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

/// Auditoría 7: abrir el lector sobre una vista de consentimiento la
/// retiraba y dejaba detrás el expediente. Ahora tapa lo que haya y, al
/// cancelar, la persona vuelve a la misma vista, que sigue valiendo.
#[test]
fn qr_reader_cancelled_returns_to_the_view_it_covered() {
    let (mut desk, issued) = Desk::with_initial();
    desk.unlock(DesktopMode::Viewer);
    desk.offer(issued.file.clone());
    let ticket = preview_id(desk.run(pick_exchange()));
    desk.run(Action::ScanStart {});
    assert!(probe::is_scanning(&desk.controller));
    let back = desk.run(Action::ScanCancel {});
    assert_eq!(preview_id(back), ticket);
    let accepted = desk.run(Action::AcceptDelivery(AcceptDelivery {
        preview_id: ticket,
    }));
    assert_eq!(case_of(accepted).receipt_id, issued.receipt_id);
}

/// Y decidir con el lector abierto lo cierra y decide sobre esa vista.
#[test]
fn qr_reader_over_a_view_closes_when_the_view_is_decided() {
    let (mut desk, issued) = Desk::with_initial();
    desk.unlock(DesktopMode::Viewer);
    desk.offer(issued.file.clone());
    let ticket = preview_id(desk.run(pick_exchange()));
    desk.run(Action::ScanStart {});
    let accepted = desk.run(Action::AcceptDelivery(AcceptDelivery {
        preview_id: ticket,
    }));
    assert!(!probe::is_scanning(&desk.controller));
    assert_eq!(case_of(accepted).receipt_id, issued.receipt_id);
}

/// Volver a abrir el lector ya abierto empieza de nuevo sobre la misma
/// pantalla; si entonces el almacén no deja comprobar el expediente, el
/// lector que había sigue abierto.
#[test]
fn qr_reader_reopened_over_a_store_that_fails_stays_as_it_was() {
    use sealedlines_app::Mode as StoreMode;
    let gate = MemoryGate::default();
    let mut desk = Desk::over(Box::new(gate.clone()));
    desk.unlock(DesktopMode::Source);
    desk.draft_of(&["Mensaje ficticio uno", "Mensaje ficticio dos"]);
    let ticket = preview_id(desk.run(Action::PreviewInitial(PreviewInitial {
        label: "Destino ficticio".into(),
        slots: vec![1],
    })));
    let initial = desk.file("inicial.slines");
    desk.save_to(initial.clone());
    desk.run(Action::Commit(Commit {
        preview_id: ticket,
        confirm_all: false,
        codes: false,
        file: None,
    }));
    desk.unlock(DesktopMode::Viewer);
    desk.offer(initial);
    let ticket = preview_id(desk.run(pick_exchange()));
    desk.run(Action::AcceptDelivery(AcceptDelivery {
        preview_id: ticket,
    }));
    desk.run(Action::ScanStart {});
    gate.store(StoreMode::Viewer).unwrap().refuse_reads(true);
    let refused = desk.attempt(Action::ScanStart {});
    assert_eq!(refused.error, Some(Refusal::VaultUnopenable));
    assert!(probe::is_scanning(&desk.controller));
    assert!(matches!(refused.screen, Screen::Scan { .. }));
}
