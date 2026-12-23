use super::*;

/// Fuente desbloqueada con el tramo de ejemplo y la primera entrega a la vista: devuelve su tique.
fn initial_ticket(desk: &mut Desk) -> String {
    desk.unlock(DesktopMode::Source);
    desk.import(
        ".txt",
        include_bytes!("../../../../examples/whatsapp/android.txt"),
    );
    desk.run(Action::PrepareRange(PrepareRange { start: 2, end: 4 }));
    desk.run(Action::AcceptRange(AcceptRange {
        boundaries: true,
        participants: true,
        warnings: true,
    }));
    preview_id(desk.run(Action::PreviewInitial(PreviewInitial {
        label: "Redacción ficticia".into(),
        slots: vec![3],
    })))
}
/// Primera entrega mostrada como códigos, sin diálogo ni archivo. Devuelve los códigos, el recibo y los bytes guardados.
fn source_shows_initial_as_codes(desk: &mut Desk) -> (Vec<Matrix>, String, Vec<u8>) {
    let ticket = initial_ticket(desk);
    let (view, events) = capture(|| {
        desk.run(Action::Commit(Commit {
            preview_id: ticket,
            confirm_all: false,
            codes: true,
        }))
    });
    let json = serde_json::to_string(&view).unwrap();
    assert!(!json.contains("Si haces") && !json.contains("La cita"));
    let initial = frames_of(view, OperationKind::Initial);
    assert!(initial.len() > 1);
    assert_eq!(
        named(&events, "delivery.export_result")[0]["result"],
        "reserved"
    );
    let shown = named(&events, "codes.shown");
    assert_eq!(shown.len(), 1);
    assert_eq!(shown[0]["kind"], "initial");
    assert_eq!(shown[0]["count"], initial.len());
    assert!(named(&events, "delivery.written").is_empty());
    // El sondeo conserva los códigos en pantalla.
    assert_eq!(
        frames_of(desk.run(Action::Status {}), OperationKind::Initial),
        initial
    );
    let case = case_of(desk.run(Action::CodesDone {}));
    let id = case.receipt_id.clone();
    // La salida queda guardada y sin marcar como escrita.
    assert_eq!(case.operations, [("initial".to_owned(), false)]);
    let stored = probe::store(&mut desk.controller)
        .reserved(&id, &OperationId::initial())
        .unwrap();
    assert_eq!(initial, codes::matrices(&stored).unwrap());
    (initial, id, stored)
}
/// Repetir la misma salida por códigos no vuelve a firmar: mismos códigos.
fn retry_shows_the_same_codes(desk: &mut Desk, initial: &[Matrix]) {
    let ticket = preview_id(desk.run(Action::Retry(Retry {
        operation: "initial".into(),
    })));
    let again = desk.run(Action::Commit(Commit {
        preview_id: ticket,
        confirm_all: false,
        codes: true,
    }));
    assert_eq!(frames_of(again, OperationKind::Initial), initial);
}
/// La cámara del lector lee la entrega, llega al mismo resumen sin contenido y pide el 02 como un único código.
fn viewer_reads_initial_and_requests(
    desk: &mut Desk,
    initial: &[Matrix],
    stored: &[u8],
) -> (Vec<Matrix>, u16) {
    desk.unlock(DesktopMode::Viewer);
    let (view, events) = capture(|| scan_all(desk, initial));
    assert!(!probe::is_scanning(&desk.controller));
    let json = serde_json::to_string(&view).unwrap();
    assert!(!json.contains("Si haces"));
    assert_eq!(named(&events, "codes.scan_started").len(), 1);
    let received = named(&events, "codes.received");
    assert_eq!(received.len(), 1);
    assert_eq!(received[0]["bytes"], stored.len());
    assert_eq!(named(&events, "exchange.opened")[0]["kind"], "initial");
    let Screen::Preview { preview } = &view.screen else {
        panic!("Resumen verificado")
    };
    assert_eq!(preview.purpose, Purpose::Delivery);
    let delivered = preview.positions.clone();
    assert_eq!(delivered.len(), 1);
    let ticket = preview_id(view);
    let view = desk.run(Action::AcceptDelivery(AcceptDelivery {
        preview_id: ticket,
    }));
    let json = serde_json::to_string(&view).unwrap();
    assert!(json.contains("Si haces") && !json.contains("La cita"));
    // El recibo es v2: un cubo de dieciséis posiciones con una a la vista.
    let position = previous_of(&view);
    let case = case_of(view);
    assert_eq!(case.lines.len(), 16);
    assert_eq!(revealed(&case.lines), delivered);
    assert_eq!(position + 1, delivered[0]);

    // Petición del mensaje anterior como un único código.
    let request = frames_of(
        desk.run(Action::Request(Request {
            position,
            codes: true,
        })),
        OperationKind::Request,
    );
    assert_eq!(request.len(), 1);
    (request, position)
}
/// La fuente lee la petición, la revisa y responde con códigos. Devuelve los códigos y los bytes de la ampliación.
fn source_reads_request_and_grants(
    desk: &mut Desk,
    request: &[Matrix],
    requested: u16,
    id: &str,
) -> (Vec<Matrix>, Vec<u8>) {
    desk.unlock(DesktopMode::Source);
    let view = scan_all(desk, request);
    let Screen::Preview { preview } = &view.screen else {
        panic!("Revisión de la petición")
    };
    assert_eq!(preview.purpose, Purpose::Grant);
    assert_eq!(preview.positions, [requested]);
    let grant = frames_of(
        desk.run(Action::Decide(Decide {
            preview_id: preview_id(view),
            approve: true,
            confirm_all: false,
            codes: true,
        })),
        OperationKind::Grant,
    );
    let grant_bytes = {
        let vault = probe::store(&mut desk.controller);
        let operation_id = vault
            .outputs(id)
            .unwrap()
            .into_iter()
            .map(|output| output.operation_id)
            .find(|operation_id| *operation_id != OperationId::initial())
            .unwrap();
        vault.reserved(id, &operation_id).unwrap()
    };
    (grant, grant_bytes)
}
/// Una copia alterada llega completa por la cámara y se rechaza en la verificación de siempre, sin tocar el expediente.
fn viewer_rejects_tampered_grant(desk: &mut Desk, grant_bytes: &[u8], id: &str) {
    desk.unlock(DesktopMode::Viewer);
    desk.run(Action::OpenCase(OpenCase { id: id.to_owned() }));
    let mut tampered = grant_bytes.to_vec();
    let middle = tampered.len() / 2;
    tampered[middle] = if tampered[middle] == b'A' { b'B' } else { b'A' };
    let forged = codes::matrices(&tampered).unwrap();
    desk.run(Action::ScanStart {});
    let mut rejected = None;
    for matrix in &forged {
        rejected = Some(desk.attempt(frame_action(matrix)));
    }
    let rejected = rejected.unwrap();
    assert!(rejected.error.is_some());
    assert!(!probe::is_scanning(&desk.controller));
    let json = serde_json::to_string(&rejected).unwrap();
    assert!(matches!(rejected.screen, Screen::Case { .. }));
    assert!(!json.contains("Voy a denunciar"));
}
/// Lectura real con ruido: imagen sin códigos, un código ajeno, tramas de otro envío y repeticiones. El progreso se conserva.
fn viewer_reads_grant_through_noise(desk: &mut Desk, grant: &[Matrix], initial: &[Matrix]) {
    desk.run(Action::ScanStart {});
    desk.run(blank_frame());
    desk.run(frame_action(&grant[0]));
    let ((foreign, repeated), events) = capture(|| {
        (
            desk.attempt(frame_action(&initial[0])),
            desk.attempt(frame_action(&initial[1])),
        )
    });
    assert_eq!(
        foreign.error.as_deref(),
        Some(CodeError::Foreign.to_string().as_str())
    );
    assert!(repeated.error.is_some());
    // El mismo motivo se anota una sola vez.
    let warned = named(&events, "codes.frame_rejected");
    assert_eq!(warned.len(), 1);
    assert_eq!(warned[0]["error_code"], "QR_FOREIGN");
    assert!(matches!(foreign.screen, Screen::Scan { received: 1, total } if total == grant.len()));
    desk.run(frame_action(&grant[0]));
    let mut view = None;
    for matrix in &grant[1..] {
        view = Some(desk.run(frame_action(matrix)));
    }
    let view = desk.run(Action::AcceptDelivery(AcceptDelivery {
        preview_id: preview_id(view.unwrap()),
    }));
    let json = serde_json::to_string(&view).unwrap();
    assert!(json.contains("Voy a denunciar") && !json.contains("La cita"));
}

#[test]
fn qr_full_exchange_by_codes_uses_the_same_checks_and_writes_no_file() {
    let mut desk = Desk::memory();

    let (initial, id, stored) = source_shows_initial_as_codes(&mut desk);
    retry_shows_the_same_codes(&mut desk, &initial);
    let (request, requested) = viewer_reads_initial_and_requests(&mut desk, &initial, &stored);
    let (grant, grant_bytes) =
        source_reads_request_and_grants(&mut desk, &request, requested, &id);
    viewer_rejects_tampered_grant(&mut desk, &grant_bytes, &id);
    viewer_reads_grant_through_noise(&mut desk, &grant, &initial);

    // Ningún diálogo se ha usado y no existe ningún archivo de intercambio.
    assert_eq!(slines_in(desk.temp.path()), 0);
    assert!(desk.dialogs.save.borrow().is_empty() && desk.dialogs.open.borrow().is_empty());
}

/// Imágenes con forma inválida: código estable y lector intacto.
fn reader_survives_malformed_images(desk: &mut Desk) {
    desk.unlock(DesktopMode::Viewer);
    desk.run(Action::ScanStart {});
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
        assert_eq!(
            view.error.as_deref(),
            Some(CodeError::Image.to_string().as_str())
        );
        assert!(matches!(view.screen, Screen::Scan { .. }));
    }
    assert!(probe::is_scanning(&desk.controller));
}

#[test]
fn qr_reader_closes_on_lock_cancel_and_any_other_action() {
    let mut desk = Desk::memory();
    // Bloqueado no hay lector.
    assert!(desk.attempt(Action::ScanStart {}).error.is_some());
    assert!(!probe::is_scanning(&desk.controller));
    desk.unlock(DesktopMode::Viewer);
    let view = desk.run(Action::ScanStart {});
    assert!(matches!(
        view.screen,
        Screen::Scan {
            received: 0,
            total: 0
        }
    ));
    // Cancelar vuelve a la lista y suelta el lector.
    let view = desk.run(Action::ScanCancel {});
    assert!(matches!(view.screen, Screen::Cases { .. }));
    assert!(!probe::is_scanning(&desk.controller));
    // Una imagen tardía no reabre nada ni cambia de pantalla.
    let late = desk.attempt(blank_frame());
    assert!(late.error.is_some());
    assert!(matches!(late.screen, Screen::Cases { .. }));
    // Otra acción cierra el lector.
    desk.run(Action::ScanStart {});
    desk.run(Action::List(List { page: 0 }));
    assert!(!probe::is_scanning(&desk.controller));
    // También cuando la acción no cambia de pantalla por sí misma: un
    // diálogo de archivo cancelado no deja el lector a medias.
    desk.run(Action::ScanStart {});
    let view = desk.run(Action::ChooseExchange {});
    assert!(matches!(view.screen, Screen::Cases { .. }));
    assert!(!probe::is_scanning(&desk.controller));
    // Bloquear lo cierra y las imágenes dejan de admitirse.
    desk.run(Action::ScanStart {});
    desk.run(Action::Lock {});
    assert!(!probe::is_scanning(&desk.controller));
    let locked = desk.attempt(blank_frame());
    assert_eq!(locked.error.as_deref(), Some("Desbloquea el almacén"));
    assert!(matches!(locked.screen, Screen::Unlock { .. }));
    // Las imágenes de la cámara no aplazan el bloqueo por inactividad.
    desk.unlock(DesktopMode::Viewer);
    desk.run(Action::ScanStart {});
    elapse(Duration::from_secs(299));
    desk.run(blank_frame());
    elapse(Duration::from_secs(2));
    assert!(desk.attempt(blank_frame()).locked);
    assert!(!probe::is_scanning(&desk.controller));
    reader_survives_malformed_images(&mut desk);
}

#[test]
fn qr_output_too_large_for_codes_is_refused_before_reserving() {
    let mut desk = Desk::unlocked(DesktopMode::Source);
    let texts: Vec<String> = (0..8)
        .map(|number| format!("Texto ficticio {number} ").repeat(400))
        .collect();
    let texts: Vec<&str> = texts.iter().map(String::as_str).collect();
    desk.draft_of(&texts);
    let ticket = preview_id(desk.run(Action::PreviewInitial(PreviewInitial {
        label: "Ejemplo".into(),
        slots: (1..=8).collect(),
    })));
    let (view, events) = capture(|| {
        desk.attempt(Action::Commit(Commit {
            preview_id: ticket,
            confirm_all: true,
            codes: true,
        }))
    });
    assert_eq!(
        view.error.as_deref(),
        Some(CodeError::TooLarge.to_string().as_str())
    );
    let refused = named(&events, "codes.rejected");
    assert_eq!(refused.len(), 1);
    assert_eq!(refused[0]["error_code"], "QR_TOO_LARGE");
    assert_eq!(refused[0]["limit"], codes::MAX_TRANSFER);
    // Nada se ha reservado ni guardado: sigue sin expedientes.
    assert!(
        probe::store(&mut desk.controller)
            .list_cases(0)
            .unwrap()
            .is_empty()
    );
}
