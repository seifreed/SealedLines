use super::*;

/// Fuente desbloqueada con el tramo de ejemplo y la primera entrega a la vista: devuelve su tique.
fn initial_ticket(c: &mut Controller, d: &Dialog) -> String {
    unlock(c, DesktopMode::Source, d);
    c.drafting.import = Some(
        ImportSession::parse(include_bytes!("../../../../examples/whatsapp/android.txt")).unwrap(),
    );
    run(c, Action::PrepareRange { start: 2, end: 4 }, d);
    run(
        c,
        Action::AcceptRange {
            boundaries: true,
            participants: true,
            warnings: true,
        },
        d,
    );
    preview_id(run(
        c,
        Action::PreviewInitial {
            label: "Redacción ficticia".into(),
            slots: vec![3],
        },
        d,
    ))
}
/// Primera entrega mostrada como códigos, sin diálogo ni archivo. Devuelve los códigos, el recibo y los bytes guardados.
fn source_shows_initial_as_codes(c: &mut Controller, d: &Dialog) -> (Vec<Matrix>, String, Vec<u8>) {
    let ticket = initial_ticket(c, d);
    let (view, events) = capture(|| {
        run(
            c,
            Action::Commit {
                preview_id: ticket,
                confirm_all: false,
                codes: true,
            },
            d,
        )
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
        frames_of(run(c, Action::Status {}, d), OperationKind::Initial),
        initial
    );
    let case = case_of(run(c, Action::CodesDone {}, d));
    let id = case.receipt_id.clone();
    // La salida queda guardada y sin marcar como escrita.
    assert_eq!(case.operations, [("initial".to_owned(), false)]);
    let stored = c
        .session
        .vault
        .as_mut()
        .unwrap()
        .reserved(&id, &OperationId::initial())
        .unwrap();
    assert_eq!(initial, codes::matrices(&stored).unwrap());
    (initial, id, stored)
}
/// Repetir la misma salida por códigos no vuelve a firmar: mismos códigos.
fn retry_shows_the_same_codes(c: &mut Controller, d: &Dialog, initial: &[Matrix]) {
    let ticket = preview_id(run(
        c,
        Action::Retry {
            operation: "initial".into(),
        },
        d,
    ));
    let again = run(
        c,
        Action::Commit {
            preview_id: ticket,
            confirm_all: false,
            codes: true,
        },
        d,
    );
    assert_eq!(frames_of(again, OperationKind::Initial), initial);
}
/// La cámara del lector lee la entrega, llega al mismo resumen sin contenido y pide el 02 como un único código.
fn viewer_reads_initial_and_requests(
    c: &mut Controller,
    d: &Dialog,
    initial: &[Matrix],
    stored: &[u8],
) -> Vec<Matrix> {
    unlock(c, DesktopMode::Viewer, d);
    let (view, events) = capture(|| scan_all(c, d, initial));
    assert!(c.scan.is_none());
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
    assert_eq!(preview.positions, [3]);
    let ticket = preview_id(view);
    let view = run(c, Action::AcceptDelivery { preview_id: ticket }, d);
    let json = serde_json::to_string(&view).unwrap();
    assert!(json.contains("Si haces") && !json.contains("La cita"));

    // Petición del 02 como un único código.
    let request = frames_of(
        run(
            c,
            Action::Request {
                position: 2,
                codes: true,
            },
            d,
        ),
        OperationKind::Request,
    );
    assert_eq!(request.len(), 1);
    request
}
/// La fuente lee la petición, la revisa y responde con códigos. Devuelve los códigos y los bytes de la ampliación.
fn source_reads_request_and_grants(
    c: &mut Controller,
    d: &Dialog,
    request: &[Matrix],
    id: &str,
) -> (Vec<Matrix>, Vec<u8>) {
    unlock(c, DesktopMode::Source, d);
    let view = scan_all(c, d, request);
    let Screen::Preview { preview } = &view.screen else {
        panic!("Revisión de la petición")
    };
    assert_eq!(preview.purpose, Purpose::Grant);
    assert_eq!(preview.positions, [2]);
    let grant = frames_of(
        run(
            c,
            Action::Decide {
                preview_id: preview_id(view),
                approve: true,
                confirm_all: false,
                codes: true,
            },
            d,
        ),
        OperationKind::Grant,
    );
    let grant_bytes = {
        let vault = c.session.vault.as_mut().unwrap();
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
fn viewer_rejects_tampered_grant(c: &mut Controller, d: &Dialog, grant_bytes: &[u8], id: &str) {
    unlock(c, DesktopMode::Viewer, d);
    run(c, Action::OpenCase { id: id.to_owned() }, d);
    let mut tampered = grant_bytes.to_vec();
    let middle = tampered.len() / 2;
    tampered[middle] = if tampered[middle] == b'A' { b'B' } else { b'A' };
    let forged = codes::matrices(&tampered).unwrap();
    run(c, Action::ScanStart {}, d);
    let mut rejected = None;
    for matrix in &forged {
        rejected = Some(c.dispatch(frame_action(matrix), d));
    }
    let rejected = rejected.unwrap();
    assert!(rejected.error.is_some());
    assert!(c.scan.is_none());
    let json = serde_json::to_string(&rejected).unwrap();
    assert!(matches!(rejected.screen, Screen::Case { .. }));
    assert!(!json.contains("Voy a denunciar"));
}
/// Lectura real con ruido: imagen sin códigos, un código ajeno, tramas de otro envío y repeticiones. El progreso se conserva.
fn viewer_reads_grant_through_noise(
    c: &mut Controller,
    d: &Dialog,
    grant: &[Matrix],
    initial: &[Matrix],
) {
    run(c, Action::ScanStart {}, d);
    run(c, blank_frame(), d);
    run(c, frame_action(&grant[0]), d);
    let ((foreign, repeated), events) = capture(|| {
        (
            c.dispatch(frame_action(&initial[0]), d),
            c.dispatch(frame_action(&initial[1]), d),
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
    run(c, frame_action(&grant[0]), d);
    let mut view = None;
    for matrix in &grant[1..] {
        view = Some(run(c, frame_action(matrix), d));
    }
    let view = run(
        c,
        Action::AcceptDelivery {
            preview_id: preview_id(view.unwrap()),
        },
        d,
    );
    let json = serde_json::to_string(&view).unwrap();
    assert!(json.contains("Voy a denunciar") && !json.contains("La cita"));
}

#[test]
fn qr_full_exchange_by_codes_uses_the_same_checks_and_writes_no_file() {
    let _serial = sealedlines_store::test_support::TEST_LOCK.lock();
    let temp = tempfile::tempdir().unwrap();
    let d = dialogs();
    let mut c = controller(temp.path().join("vaults"));

    let (initial, id, stored) = source_shows_initial_as_codes(&mut c, &d);
    retry_shows_the_same_codes(&mut c, &d, &initial);
    let request = viewer_reads_initial_and_requests(&mut c, &d, &initial, &stored);
    let (grant, grant_bytes) = source_reads_request_and_grants(&mut c, &d, &request, &id);
    viewer_rejects_tampered_grant(&mut c, &d, &grant_bytes, &id);
    viewer_reads_grant_through_noise(&mut c, &d, &grant, &initial);

    // Ningún diálogo se ha usado y no existe ningún archivo de intercambio.
    assert_eq!(slines_in(temp.path()), 0);
    assert!(d.save.borrow().is_empty() && d.open.borrow().is_empty());
}

/// Imágenes con forma inválida: código estable y lector intacto.
fn reader_survives_malformed_images(c: &mut Controller, d: &Dialog) {
    unlock(c, DesktopMode::Viewer, d);
    run(c, Action::ScanStart {}, d);
    for (width, height, luma) in [
        (64, 64, "no es base64".to_owned()),
        (64, 65, "AAAA".to_owned()),
        (0, 0, String::new()),
        (64, 64, "A".repeat(2_000_000)),
    ] {
        let view = c.dispatch(
            Action::ScanFrame {
                width,
                height,
                luma,
            },
            d,
        );
        assert_eq!(
            view.error.as_deref(),
            Some(CodeError::Image.to_string().as_str())
        );
        assert!(matches!(view.screen, Screen::Scan { .. }));
    }
    assert!(c.scan.is_some());
}

#[test]
fn qr_reader_closes_on_lock_cancel_and_any_other_action() {
    let _serial = sealedlines_store::test_support::TEST_LOCK.lock();
    let temp = tempfile::tempdir().unwrap();
    let d = dialogs();
    let mut c = controller(temp.path().join("vaults"));
    // Bloqueado no hay lector.
    assert!(c.dispatch(Action::ScanStart {}, &d).error.is_some());
    assert!(c.scan.is_none());
    unlock(&mut c, DesktopMode::Viewer, &d);
    let view = run(&mut c, Action::ScanStart {}, &d);
    assert!(matches!(
        view.screen,
        Screen::Scan {
            received: 0,
            total: 0
        }
    ));
    // Cancelar vuelve a la lista y suelta el lector.
    let view = run(&mut c, Action::ScanCancel {}, &d);
    assert!(matches!(view.screen, Screen::Cases { .. }));
    assert!(c.scan.is_none());
    // Una imagen tardía no reabre nada ni cambia de pantalla.
    let late = c.dispatch(blank_frame(), &d);
    assert!(late.error.is_some());
    assert!(matches!(late.screen, Screen::Cases { .. }));
    // Otra acción cierra el lector.
    run(&mut c, Action::ScanStart {}, &d);
    run(&mut c, Action::List { page: 0 }, &d);
    assert!(c.scan.is_none());
    // También cuando la acción no cambia de pantalla por sí misma: un
    // diálogo de archivo cancelado no deja el lector a medias.
    run(&mut c, Action::ScanStart {}, &d);
    let view = run(&mut c, Action::ChooseExchange {}, &d);
    assert!(matches!(view.screen, Screen::Cases { .. }));
    assert!(c.scan.is_none());
    // Bloquear lo cierra y las imágenes dejan de admitirse.
    run(&mut c, Action::ScanStart {}, &d);
    run(&mut c, Action::Lock {}, &d);
    assert!(c.scan.is_none());
    let locked = c.dispatch(blank_frame(), &d);
    assert_eq!(locked.error.as_deref(), Some("Desbloquea el almacén"));
    assert!(matches!(locked.screen, Screen::Unlock { .. }));
    // Las imágenes de la cámara no aplazan el bloqueo por inactividad.
    unlock(&mut c, DesktopMode::Viewer, &d);
    run(&mut c, Action::ScanStart {}, &d);
    c.session.last_activity = wall_now() - Duration::from_secs(299);
    run(&mut c, blank_frame(), &d);
    c.session.last_activity = wall_now() - Duration::from_secs(301);
    assert!(c.dispatch(blank_frame(), &d).locked);
    assert!(c.scan.is_none());
    reader_survives_malformed_images(&mut c, &d);
}

#[test]
fn qr_output_too_large_for_codes_is_refused_before_reserving() {
    let _serial = sealedlines_store::test_support::TEST_LOCK.lock();
    let temp = tempfile::tempdir().unwrap();
    let d = dialogs();
    let mut c = controller(temp.path().join("vaults"));
    unlock(&mut c, DesktopMode::Source, &d);
    c.drafting.draft = Some(
        (0..8)
            .map(|n| FrozenLine {
                alias: "A".into(),
                text: format!("Texto ficticio {n} ").repeat(400),
            })
            .collect(),
    );
    let ticket = preview_id(run(
        &mut c,
        Action::PreviewInitial {
            label: "Ejemplo".into(),
            slots: (1..=8).collect(),
        },
        &d,
    ));
    let (view, events) = capture(|| {
        c.dispatch(
            Action::Commit {
                preview_id: ticket,
                confirm_all: true,
                codes: true,
            },
            &d,
        )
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
        c.session
            .vault
            .as_ref()
            .unwrap()
            .list_cases(0)
            .unwrap()
            .is_empty()
    );
    assert!(named(&events, "outbox.reserve").is_empty());
}
