use super::*;

#[test]
fn v22_v27_role_mode_and_inactivity_clear_private_views() {
    let _serial = crate::test_support::TEST_LOCK.lock();
    let temp = tempfile::tempdir().unwrap();
    let d = dialogs();
    let mut c = Controller::new(temp.path().join("vaults"));
    unlock(&mut c, DesktopMode::Viewer, &d);
    assert!(c.dispatch(Action::Import {}, &d).error.is_some());
    c.session.last_activity = SystemTime::now() - Duration::from_secs(301);
    assert!(c.view().locked);
    unlock(&mut c, DesktopMode::Source, &d);
    c.drafting.draft = Some(vec![FrozenLine {
        alias: "A".into(),
        text: "PRIVATE_SENTINEL".into(),
    }]);
    c.display.screen = Screen::Draft {
        lines: private_lines(c.drafting.draft.as_ref().unwrap()),
    };
    run(
        &mut c,
        Action::SelectMode {
            mode: DesktopMode::Viewer,
        },
        &d,
    );
    assert!(
        !serde_json::to_string(&c.view())
            .unwrap()
            .contains("PRIVATE_SENTINEL")
    );
    assert!(c.drafting.draft.is_none());
    assert!(c.session.vault.is_none());
    assert!(serde_json::from_str::<Action>(r#"{"type":"import","path":"forbidden"}"#).is_err());
}
#[test]
fn imp_desktop_date_question_error_codes_and_detected_source() {
    let _serial = crate::test_support::TEST_LOCK.lock();
    let temp = tempfile::tempdir().unwrap();
    let d = dialogs();
    let mut c = Controller::new(temp.path().join("vaults"));
    unlock(&mut c, DesktopMode::Source, &d);
    let file = |name: &str, bytes: &[u8]| {
        let path = temp.path().join(name);
        std::fs::write(&path, bytes).unwrap();
        path
    };
    // Archivo sin prueba del orden de fecha: se pregunta antes de revisar.
    d.open.borrow_mut().push_back(file(
        "ambigua.txt",
        include_bytes!("../../../../../examples/whatsapp/fecha-ambigua.txt"),
    ));
    let v = run(&mut c, Action::Import {}, &d);
    assert!(matches!(
        v.screen,
        Screen::Import {
            profile: "android",
            date_order: None,
            date_by_person: false,
            date_question: Some((3, 4)),
            ..
        }
    ));
    assert_eq!(v.error_code, None);
    let v = c.dispatch(Action::PrepareRange { start: 2, end: 4 }, &d);
    assert_eq!(v.error_code, Some("IMP_DATE_ORDER"));
    assert_eq!(v.error.as_deref(), Some(ImportError::DateOrder.message()));
    assert!(matches!(v.screen, Screen::Import { .. }));
    let v = run(&mut c, Action::SetDateOrder { day_first: false }, &d);
    assert!(matches!(
        v.screen,
        Screen::Import {
            date_order: Some("month_day"),
            date_by_person: true,
            date_question: Some((3, 4)),
            ..
        }
    ));
    let v = run(&mut c, Action::PrepareRange { start: 2, end: 4 }, &d);
    let Screen::Range { warnings, .. } = v.screen else {
        panic!("Revisión del tramo")
    };
    assert!(warnings.iter().any(|w| w.starts_with("Fecha ambigua")));
    // Archivo no reconocido: código estable, frase clara y nada guardado.
    for (name, bytes, code) in [
        (
            "compra.txt",
            include_bytes!("../../../../../examples/whatsapp/no-reconocido.txt").as_slice(),
            "IMP_HEADER",
        ),
        ("roto.txt", b"\xff\xfe".as_slice(), "IMP_ENCODING"),
        ("chat.zip", b"PK".as_slice(), "IMP_INPUT"),
        (
            "cuenta.json",
            include_bytes!("../../../../../examples/telegram/cuenta-completa.json").as_slice(),
            "IMP_JSON",
        ),
    ] {
        d.open.borrow_mut().push_back(file(name, bytes));
        let v = c.dispatch(Action::Import {}, &d);
        assert_eq!(v.error_code, Some(code), "{name}");
        let message = v.error.unwrap();
        assert!(
            !message.contains("IMP_") && !message.contains(name),
            "{name}"
        );
    }
    assert!(
        c.session
            .vault
            .as_ref()
            .unwrap()
            .list_cases(0)
            .unwrap()
            .is_empty()
    );
    // Telegram se detecta por el archivo elegido, sin preguntar la fuente.
    d.open.borrow_mut().push_back(file(
        "result.JSON",
        include_bytes!("../../../../../examples/telegram/result.json"),
    ));
    let v = run(&mut c, Action::Import {}, &d);
    let Screen::Import {
        profile,
        date_order,
        date_question,
        total,
        rows,
        ..
    } = v.screen
    else {
        panic!("Revisión de la importación")
    };
    assert_eq!(
        (profile, date_order, date_question, total),
        ("telegram", Some("year_first"), None, 9)
    );
    assert!(rows[0].barrier && rows[4].barrier && !rows[1].barrier);
    assert!(
        rows[5]
            .warnings
            .iter()
            .any(|w| w.starts_with("Mensaje editado"))
    );
    assert!(
        rows[6]
            .warnings
            .iter()
            .any(|w| w.starts_with("Mensaje reenviado"))
    );
    let v = run(&mut c, Action::PrepareRange { start: 2, end: 4 }, &d);
    let Screen::Range { lines, .. } = v.screen else {
        panic!("Revisión del tramo")
    };
    assert_eq!(lines.len(), 3);
}
#[test]
fn v02_v05_v15_desktop_controller_full_flow_and_minimal_projections() {
    let _serial = crate::test_support::TEST_LOCK.lock();
    let temp = tempfile::tempdir().unwrap();
    let d = dialogs();
    let mut c = Controller::new(temp.path().join("vaults"));
    unlock(&mut c, DesktopMode::Source, &d);
    c.drafting.import = Some(
        ImportSession::parse(include_bytes!(
            "../../../../../examples/whatsapp/android.txt"
        ))
        .unwrap(),
    );
    run(&mut c, Action::PrepareRange { start: 2, end: 4 }, &d);
    run(
        &mut c,
        Action::AcceptRange {
            boundaries: true,
            participants: true,
            warnings: true,
        },
        &d,
    );
    let ticket = preview_id(run(
        &mut c,
        Action::PreviewInitial {
            label: "Redacción ficticia".into(),
            slots: vec![3],
        },
        &d,
    ));
    let initial = temp.path().join("initial.slines");
    d.save.borrow_mut().push_back(initial.clone());
    let v = run(
        &mut c,
        Action::Commit {
            preview_id: ticket.clone(),
            confirm_all: false,
            codes: false,
        },
        &d,
    );
    let Screen::Case { case } = v.screen else {
        panic!("Caso guardado")
    };
    let id = case.receipt_id;
    assert!(
        c.dispatch(
            Action::Commit {
                preview_id: ticket,
                confirm_all: false,
                codes: false
            },
            &d
        )
        .error
        .is_some()
    );
    unlock(&mut c, DesktopMode::Viewer, &d);
    d.open.borrow_mut().push_back(initial);
    let v = run(&mut c, Action::ChooseExchange {}, &d);
    let json = serde_json::to_string(&v).unwrap();
    assert!(!json.contains("Si haces"));
    assert!(!json.contains("La cita"));
    let ticket = preview_id(v);
    let v = run(&mut c, Action::AcceptDelivery { preview_id: ticket }, &d);
    let json = serde_json::to_string(&v).unwrap();
    assert!(json.contains("Si haces"));
    assert!(!json.contains("La cita"));
    assert!(!json.contains("Iris"));
    let request = temp.path().join("request.slines");
    d.save.borrow_mut().push_back(request.clone());
    run(
        &mut c,
        Action::Request {
            position: 2,
            codes: false,
        },
        &d,
    );
    run(&mut c, Action::CancelRequest { position: 2 }, &d);
    run(&mut c, Action::ReactivateRequest { position: 2 }, &d);
    unlock(&mut c, DesktopMode::Source, &d);
    d.open.borrow_mut().push_back(request);
    let ticket = preview_id(run(&mut c, Action::ChooseExchange {}, &d));
    let grant = temp.path().join("grant.slines");
    d.save.borrow_mut().push_back(grant.clone());
    run(
        &mut c,
        Action::Decide {
            preview_id: ticket,
            approve: true,
            confirm_all: false,
            codes: false,
        },
        &d,
    );
    unlock(&mut c, DesktopMode::Viewer, &d);
    run(&mut c, Action::OpenCase { id: id.clone() }, &d);
    d.open.borrow_mut().push_back(grant);
    let ticket = preview_id(run(&mut c, Action::ChooseExchange {}, &d));
    let v = run(&mut c, Action::AcceptDelivery { preview_id: ticket }, &d);
    let json = serde_json::to_string(&v).unwrap();
    assert!(json.contains("Voy a denunciar"));
    assert!(!json.contains("La cita"));
    run(&mut c, Action::Lock {}, &d);
    assert!(
        !serde_json::to_string(&c.view())
            .unwrap()
            .contains("Voy a denunciar")
    );
}
#[test]
fn v18_preview_expiry_and_demo_use_real_verifier_without_persistence() {
    let _serial = crate::test_support::TEST_LOCK.lock();
    let temp = tempfile::tempdir().unwrap();
    let d = dialogs();
    let root = temp.path().join("vaults");
    let mut c = Controller::new(root.clone());
    let view = run(&mut c, Action::Demo {}, &d);
    assert!(!root.exists());
    assert!(!serde_json::to_string(&view).unwrap().contains("La cita"));
    let preview = run(&mut c, Action::DemoStep { approve: true }, &d);
    let Screen::Demo { lines, .. } = preview.screen else {
        panic!("Falta consentimiento ficticio")
    };
    assert!(matches!(lines[0], Line::Private { position: 1 }));
    assert!(matches!(lines[1], Line::Revealed { position: 2, .. }));
    assert!(
        matches!(lines[2], Line::Revealed { position: 3, .. }),
        "El 03 ya está autorizado y debe permanecer en el acumulado"
    );
    let view = run(&mut c, Action::DemoStep { approve: true }, &d);
    assert!(
        serde_json::to_string(&view)
            .unwrap()
            .contains("Voy a denunciar")
    );
    assert!(!root.exists());
    unlock(&mut c, DesktopMode::Source, &d);
    c.drafting.draft = Some(vec![FrozenLine {
        alias: "A".into(),
        text: "Ficticio".into(),
    }]);
    let id = preview_id(run(
        &mut c,
        Action::PreviewInitial {
            label: "Ejemplo".into(),
            slots: vec![1],
        },
        &d,
    ));
    c.focus.ticket.as_mut().unwrap().created = SystemTime::now() - Duration::from_secs(121);
    assert!(
        c.dispatch(
            Action::Commit {
                preview_id: id,
                confirm_all: true,
                codes: false
            },
            &d
        )
        .error
        .is_some()
    );
    assert!(
        c.session
            .vault
            .as_ref()
            .unwrap()
            .list_cases(0)
            .unwrap()
            .is_empty()
    );
}
#[test]
fn demo_denial_discrepancies_recipient_and_restart_are_ephemeral() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("sin-almacen");
    let d = dialogs();
    let mut c = Controller::new(root.clone());
    run(&mut c, Action::Demo {}, &d);
    let id = c.demo.as_ref().unwrap().viewer.receipt_id().to_owned();
    run(&mut c, Action::DemoStep { approve: true }, &d);
    let denied = run(&mut c, Action::DemoStep { approve: false }, &d);
    assert!(denied.message.contains("no se ha creado ninguna respuesta"));
    assert_eq!(c.demo.as_ref().unwrap().files.len(), 1);
    assert!(
        !serde_json::to_string(&denied)
            .unwrap()
            .contains("Voy a denunciar")
    );
    run(&mut c, Action::DemoStep { approve: true }, &d);
    run(&mut c, Action::DemoStep { approve: true }, &d);
    let before = c.demo.as_ref().unwrap().viewer.snapshot().unwrap();
    for different_receipt in [false, true] {
        let v = run(&mut c, Action::DemoCheck { different_receipt }, &d);
        assert!(v.message.contains("verificador rechazó"));
        assert_eq!(id, c.demo.as_ref().unwrap().viewer.receipt_id());
        assert_eq!(
            *before,
            *c.demo.as_ref().unwrap().viewer.snapshot().unwrap()
        );
        let json = serde_json::to_string(&v).unwrap();
        assert!(json.contains("Voy a denunciar") && json.contains("Si haces eso"));
        assert!(!json.contains("La cita"));
    }
    let v = run(&mut c, Action::DemoRecipient {}, &d);
    let Screen::Demo {
        files: Some(files), ..
    } = v.screen
    else {
        panic!("Archivos autorizados")
    };
    assert_eq!(files.len(), 3);
    for file in files {
        read_document(Document::Envelope, file.as_bytes()).unwrap();
    }
    run(&mut c, Action::Demo {}, &d);
    assert_ne!(id, c.demo.as_ref().unwrap().viewer.receipt_id());
    run(&mut c, Action::Home {}, &d);
    assert!(c.demo.is_none() && !root.exists());
    assert!(Controller::new(root.clone()).demo.is_none());
    assert!(!root.exists());
}
#[test]
fn exposure_counts_cumulative_positions_without_anonymity_score() {
    for (total, shared, expected) in [
        (256, 3, "98,83"),
        (3, 1, "66,67"),
        (1, 1, "0,00"),
        (1, 0, "100,00"),
        (0, 0, "0,00"),
    ] {
        let lines: Vec<Line> = (1..=total)
            .map(|p| {
                if p <= shared {
                    Line::Revealed {
                        position: p,
                        alias: "A".into(),
                        text: "Ficticio".into(),
                    }
                } else {
                    Line::Private { position: p }
                }
            })
            .collect();
        let report = Exposure::from_lines(&lines);
        assert_eq!(report.total, total as usize);
        assert_eq!(report.shared, shared as usize);
        assert_eq!(report.private, (total - shared) as usize);
        assert_eq!(report.private_percent, expected);
    }
}
