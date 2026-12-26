//! Las dos partes se leen los códigos con la cámara: mismo resumen, mismas
//! verificaciones y mismos rechazos que por archivo.
use super::shown::{
    assert_initial_is_shown_as_codes, assert_polling_keeps_the_codes,
    assert_retry_shows_the_same_codes,
};
use super::*;
use stage::Staged;

/// El lector lee con la cámara todos los códigos de una entrega.
fn viewer_scans(desk: &mut Desk, frames: &[Matrix]) -> (View, Vec<Value>) {
    desk.unlock(DesktopMode::Viewer);
    capture(|| scan_all(desk, frames))
}
/// La lectura completa cierra el lector y deja el mismo resumen sin
/// contenido que un archivo. Devuelve las posiciones que trae la entrega.
fn assert_scan_ends_in_the_verified_summary(
    desk: &Desk,
    view: &View,
    events: &[Value],
    stored: &[u8],
) -> Vec<u16> {
    assert!(!probe::is_scanning(&desk.controller));
    assert_eq!(view.notice, Some(Notice::ScanDone));
    let json = serde_json::to_string(&view).unwrap();
    assert!(!json.contains("Si haces"));
    assert_eq!(named(events, "codes.scan_started").len(), 1);
    let received = named(events, "codes.received");
    assert_eq!(received.len(), 1);
    assert_eq!(received[0]["bytes"], stored.len());
    assert_eq!(named(events, "exchange.opened")[0]["kind"], "initial");
    let Screen::Preview { preview } = &view.screen else {
        panic!("Resumen verificado")
    };
    assert_eq!(preview.purpose, Purpose::Delivery);
    let delivered = preview.positions.clone();
    assert_eq!(delivered.len(), 1);
    delivered
}
/// El lector acepta el resumen que tiene delante.
fn accept_summary(desk: &mut Desk, summary: View) -> View {
    let ticket = preview_id(summary);
    desk.run(Action::AcceptDelivery(AcceptDelivery {
        preview_id: ticket,
    }))
}
/// La entrega leída por códigos se incorpora como la de un archivo. El
/// recibo es v2: un cubo de dieciséis posiciones con una a la vista.
/// Devuelve la posición anterior a la entregada.
fn assert_scanned_delivery_is_incorporated(view: View, delivered: &[u16]) -> u16 {
    let json = serde_json::to_string(&view).unwrap();
    assert!(json.contains("Si haces") && !json.contains("La cita"));
    let position = previous_of(&view);
    let case = case_of(view);
    assert_eq!(case.lines.len(), 16);
    assert_eq!(revealed(&case.lines), delivered);
    assert_eq!(position + 1, delivered[0]);
    position
}
/// El lector pide esa posición mostrando la petición como códigos.
fn request_as_codes(desk: &mut Desk, position: u16) -> Vec<Matrix> {
    frames_of(
        desk.run(Action::Request(Request {
            position,
            codes: true,
            file: None,
        })),
        OperationKind::Request,
    )
}
/// La fuente lee con la cámara los códigos de una petición.
fn source_scans(desk: &mut Desk, request: &[Matrix]) -> View {
    desk.unlock(DesktopMode::Source);
    scan_all(desk, request)
}
/// La fuente tiene delante la revisión de esa petición.
fn assert_request_is_under_review(view: &View, requested: u16) {
    let Screen::Preview { preview } = &view.screen else {
        panic!("Revisión de la petición")
    };
    assert_eq!(preview.purpose, Purpose::Grant);
    assert_eq!(preview.positions, [requested]);
}
/// La fuente aprueba la petición revisada y responde con códigos.
fn grant_as_codes(desk: &mut Desk, review: View) -> Vec<Matrix> {
    frames_of(
        desk.run(Action::Decide(Decide {
            preview_id: preview_id(review),
            approve: true,
            confirm_all: false,
            codes: true,
            file: None,
        })),
        OperationKind::Grant,
    )
}
/// Bytes de la ampliación que la fuente tiene guardada para ese recibo.
fn stored_grant(desk: &mut Desk, id: &str) -> Vec<u8> {
    let vault = probe::store(&mut desk.controller);
    let operation_id = vault
        .outputs(id)
        .unwrap()
        .into_iter()
        .map(|output| output.operation_id)
        .find(|operation_id| *operation_id != OperationId::initial())
        .unwrap();
    vault.reserved(id, &operation_id).unwrap()
}
/// El lector, con su expediente abierto, lee completa por la cámara una
/// copia alterada de la ampliación. Devuelve la vista de la última imagen.
fn viewer_scans_tampered_grant(desk: &mut Desk, grant_bytes: &[u8], id: &str) -> View {
    desk.unlock(DesktopMode::Viewer);
    desk.run(Action::OpenCase(OpenCase { id: id.to_owned() }));
    let mut tampered = grant_bytes.to_vec();
    let middle = tampered.len() / 2;
    tampered[middle] = if tampered[middle] == b'A' { b'B' } else { b'A' };
    let forged = matrices(&tampered).unwrap();
    desk.run(Action::ScanStart {});
    let mut rejected = None;
    for matrix in &forged {
        rejected = Some(desk.attempt(frame_action(matrix)));
    }
    rejected.unwrap()
}
/// La copia alterada se rechaza en la verificación de siempre, sin tocar el
/// expediente.
fn assert_tampered_grant_is_rejected(desk: &Desk, rejected: View) {
    // La rechaza el dominio al comprobarla: según dónde caiga el carácter
    // cambiado, deja de ser un documento del formato o deja de valer su firma.
    assert!(
        matches!(
            (rejected.error, rejected.error_code),
            (Some(Refusal::Format), Some("PROTO_FORMAT"))
                | (Some(Refusal::Signature), Some("PROTO_SIGNATURE"))
        ),
        "{:?}",
        rejected.error_code
    );
    assert!(!probe::is_scanning(&desk.controller));
    let json = serde_json::to_string(&rejected).unwrap();
    assert!(matches!(rejected.screen, Screen::Case { .. }));
    assert!(!json.contains("Voy a denunciar"));
}
/// Lectura real con ruido: una imagen sin códigos, la primera trama de la
/// ampliación y dos tramas de otro envío. Devuelve las vistas de las dos
/// tramas ajenas y sus eventos.
fn scan_with_noise(
    desk: &mut Desk,
    grant: &[Matrix],
    initial: &[Matrix],
) -> ((View, View), Vec<Value>) {
    desk.run(Action::ScanStart {});
    desk.run(blank_frame());
    desk.run(frame_action(&grant[0]));
    capture(|| {
        (
            desk.attempt(frame_action(&initial[0])),
            desk.attempt(frame_action(&initial[1])),
        )
    })
}
/// Las tramas de otro envío se rechazan, se anotan una sola vez y el
/// progreso se conserva.
fn assert_noise_is_refused_and_progress_kept(
    (foreign, repeated): (View, View),
    events: &[Value],
    grant: &[Matrix],
) {
    assert_eq!(foreign.error, Some(Refusal::CodesForeign));
    assert_eq!(repeated.error, Some(Refusal::CodesForeign));
    // El mismo motivo se anota una sola vez.
    let warned = named(events, "codes.frame_rejected");
    assert_eq!(warned.len(), 1);
    assert_eq!(warned[0]["error_code"], "QR_FOREIGN");
    assert!(matches!(foreign.screen, Screen::Scan { received: 1, total } if total == grant.len()));
}
/// Tras el ruido, una trama repetida y el resto completan la lectura, que
/// el lector acepta.
fn finish_scanning_and_accept(desk: &mut Desk, grant: &[Matrix]) -> View {
    desk.run(frame_action(&grant[0]));
    let mut view = None;
    for matrix in &grant[1..] {
        view = Some(desk.run(frame_action(matrix)));
    }
    desk.run(Action::AcceptDelivery(AcceptDelivery {
        preview_id: preview_id(view.unwrap()),
    }))
}
/// La ampliación leída entre ruido se incorpora: se lee lo concedido.
fn assert_scanned_grant_is_read(view: &View) {
    let json = serde_json::to_string(&view).unwrap();
    assert!(json.contains("Voy a denunciar") && !json.contains("La cita"));
}
/// Lector con su expediente abierto, y los códigos de la ampliación y de la
/// entrega inicial del intercambio preparado.
fn viewer_before_the_grant(desk: &mut Desk, granted: &Staged) -> (Vec<Matrix>, Vec<Matrix>) {
    desk.open(DesktopMode::Viewer, granted);
    (
        codes_of(&granted.file),
        codes_of(&desk.file("initial.slines")),
    )
}

/// Una imagen con una trama del envío y otra de un envío distinto: la
/// primera cuenta, la otra se rechaza, y la pantalla enseña ya ese progreso
/// junto al rechazo.
#[test]
fn qr_image_with_a_good_and_a_foreign_code_shows_the_progress_with_the_refusal() {
    let (mut desk, granted) = Desk::with_grant();
    let (grant, initial) = viewer_before_the_grant(&mut desk, &granted);
    assert!(grant.len() > 1 && initial.len() > 1);
    desk.run(Action::ScanStart {});
    let view = desk.attempt(two_codes(&grant[0], &initial[0]));
    assert_eq!(view.error, Some(Refusal::CodesForeign));
    assert!(
        matches!(view.screen, Screen::Scan { received: 1, total } if total > 1),
        "{}",
        serde_json::to_string(&view.screen).unwrap()
    );
}

/// Abrir el lector lo dice, y volver a abrirlo con tramas ya leídas empieza
/// de cero sobre la pantalla que había antes: cerrarlo vuelve a ella.
#[test]
fn qr_reader_says_it_opened_and_reopening_starts_again_over_the_same_screen() {
    let (mut desk, granted) = Desk::with_grant();
    let (grant, _) = viewer_before_the_grant(&mut desk, &granted);
    assert!(grant.len() > 1);
    let opened = desk.run(Action::ScanStart {});
    assert_eq!(opened.notice, Some(Notice::ScanStarted));
    let partial = desk.run(frame_action(&grant[0]));
    assert!(matches!(partial.screen, Screen::Scan { received: 1, .. }));
    let again = desk.run(Action::ScanStart {});
    assert_eq!(again.notice, Some(Notice::ScanStarted));
    assert!(matches!(
        again.screen,
        Screen::Scan {
            received: 0,
            total: 0
        }
    ));
    let back = desk.run(Action::ScanCancel {});
    assert_eq!(case_of(back).receipt_id, granted.receipt_id);
}

#[test]
fn qr_delivery_read_by_camera_ends_in_the_verified_summary() {
    let (mut desk, issued) = Desk::with_initial();
    let stored = std::fs::read(&issued.file).unwrap();
    let (view, events) = viewer_scans(&mut desk, &codes_of(&issued.file));
    assert_scan_ends_in_the_verified_summary(&desk, &view, &events, &stored);
}
#[test]
fn qr_delivery_read_by_camera_is_incorporated_like_a_file() {
    let (mut desk, issued) = Desk::with_initial();
    let (summary, _) = viewer_scans(&mut desk, &codes_of(&issued.file));
    let accepted = accept_summary(&mut desk, summary);
    assert_scanned_delivery_is_incorporated(accepted, &[issued.delivered]);
}
/// Petición del mensaje anterior como un único código.
#[test]
fn qr_request_fits_in_a_single_code() {
    let (mut desk, issued) = Desk::with_initial();
    let (summary, _) = viewer_scans(&mut desk, &codes_of(&issued.file));
    accept_summary(&mut desk, summary);
    let request = request_as_codes(&mut desk, issued.requested);
    assert_eq!(request.len(), 1);
}
#[test]
fn qr_request_read_by_camera_is_put_under_review() {
    let (mut desk, requested) = Desk::with_request();
    let review = source_scans(&mut desk, &codes_of(&requested.file));
    assert_request_is_under_review(&review, requested.requested);
}
#[test]
fn qr_grant_decided_after_a_scan_is_answered_with_codes() {
    let (mut desk, requested) = Desk::with_request();
    let review = source_scans(&mut desk, &codes_of(&requested.file));
    let grant = grant_as_codes(&mut desk, review);
    let stored = stored_grant(&mut desk, &requested.receipt_id);
    assert_eq!(grant, matrices(&stored).unwrap());
}
#[test]
fn qr_tampered_grant_read_by_camera_is_rejected_and_changes_nothing() {
    let (mut desk, granted) = Desk::with_grant();
    let grant_bytes = std::fs::read(&granted.file).unwrap();
    let rejected = viewer_scans_tampered_grant(&mut desk, &grant_bytes, &granted.receipt_id);
    assert_tampered_grant_is_rejected(&desk, rejected);
}
#[test]
fn qr_frames_of_another_transfer_are_refused_once_and_keep_the_progress() {
    let (mut desk, granted) = Desk::with_grant();
    let (grant, initial) = viewer_before_the_grant(&mut desk, &granted);
    let (views, events) = scan_with_noise(&mut desk, &grant, &initial);
    assert_noise_is_refused_and_progress_kept(views, &events, &grant);
}
#[test]
fn qr_grant_read_through_noise_is_incorporated() {
    let (mut desk, granted) = Desk::with_grant();
    let (grant, initial) = viewer_before_the_grant(&mut desk, &granted);
    scan_with_noise(&mut desk, &grant, &initial);
    let view = finish_scanning_and_accept(&mut desk, &grant);
    assert_scanned_grant_is_read(&view);
}

/// El intercambio entero por códigos, etapa a etapa, con las comprobaciones
/// de cada una. Devuelve el escritorio para mirar lo que dejó.
fn exchange_by_codes() -> Desk {
    let mut desk = Desk::memory();
    let (view, events) = show_initial_as_codes(&mut desk);
    let initial = assert_initial_is_shown_as_codes(view, &events);
    assert_polling_keeps_the_codes(&mut desk, &initial);
    let (id, stored) = assert_closed_codes_leave_the_output_stored(&mut desk, &initial);
    assert_retry_shows_the_same_codes(&mut desk, &initial);

    let (summary, events) = viewer_scans(&mut desk, &initial);
    let delivered = assert_scan_ends_in_the_verified_summary(&desk, &summary, &events, &stored);
    let accepted = accept_summary(&mut desk, summary);
    let requested = assert_scanned_delivery_is_incorporated(accepted, &delivered);
    let request = request_as_codes(&mut desk, requested);
    assert_eq!(request.len(), 1);

    let review = source_scans(&mut desk, &request);
    assert_request_is_under_review(&review, requested);
    let grant = grant_as_codes(&mut desk, review);
    let grant_bytes = stored_grant(&mut desk, &id);

    let rejected = viewer_scans_tampered_grant(&mut desk, &grant_bytes, &id);
    assert_tampered_grant_is_rejected(&desk, rejected);
    let (views, events) = scan_with_noise(&mut desk, &grant, &initial);
    assert_noise_is_refused_and_progress_kept(views, &events, &grant);
    let view = finish_scanning_and_accept(&mut desk, &grant);
    assert_scanned_grant_is_read(&view);
    desk
}

/// Ningún diálogo se ha usado y no existe ningún archivo de intercambio.
#[test]
fn qr_full_exchange_by_codes_uses_no_dialog_and_writes_no_file() {
    let desk = exchange_by_codes();
    assert_eq!(slines_in(desk.temp.path()), 0);
    assert!(desk.dialogs.save.borrow().is_empty() && desk.dialogs.open.borrow().is_empty());
}
