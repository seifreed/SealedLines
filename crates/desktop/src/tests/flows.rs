use super::*;

#[test]
fn v22_v27_role_mode_and_inactivity_clear_private_views() {
    let _serial = sealedlines_protocol::test_support::TEST_LOCK.lock();
    let temp = tempfile::tempdir().unwrap();
    let d = dialogs();
    let mut c = controller(temp.path().join("vaults"));
    unlock(&mut c, DesktopMode::Viewer, &d);
    assert!(c.dispatch(Action::Import {}, &d).error.is_some());
    c.session.last_activity = wall_now() - Duration::from_secs(301);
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
fn write_file(temp: &std::path::Path, name: &str, bytes: &[u8]) -> PathBuf {
    let path = temp.join(name);
    std::fs::write(&path, bytes).unwrap();
    path
}
/// Archivo sin prueba del orden de fecha: se pregunta antes de revisar.
fn ambiguous_date_is_asked_before_review(c: &mut Controller, d: &Dialog, temp: &std::path::Path) {
    d.open.borrow_mut().push_back(write_file(
        temp,
        "ambigua.txt",
        include_bytes!("../../../../examples/whatsapp/fecha-ambigua.txt"),
    ));
    let v = run(c, Action::Import {}, d);
    assert!(matches!(
        v.screen,
        Screen::Import {
            profile: Profile::Android,
            date_order: None,
            date_by_person: false,
            date_question: Some((3, 4)),
            ..
        }
    ));
    assert_eq!(v.error_code, None);
    let v = c.dispatch(Action::PrepareRange { start: 2, end: 4 }, d);
    assert_eq!(v.error_code, Some("IMP_DATE_ORDER"));
    assert_eq!(v.error.as_deref(), Some(ImportError::DateOrder.message()));
    assert!(matches!(v.screen, Screen::Import { .. }));
    let v = run(c, Action::SetDateOrder { day_first: false }, d);
    assert!(matches!(
        v.screen,
        Screen::Import {
            date_order: Some(DateOrder::MonthDay),
            date_by_person: true,
            date_question: Some((3, 4)),
            ..
        }
    ));
    let v = run(c, Action::PrepareRange { start: 2, end: 4 }, d);
    let Screen::Range { warnings, .. } = v.screen else {
        panic!("Revisión del tramo")
    };
    assert!(warnings.iter().any(|w| w.starts_with("Fecha ambigua")));
}
/// Archivo no reconocido: código estable, frase clara y nada guardado.
fn unrecognised_files_have_stable_codes(c: &mut Controller, d: &Dialog, temp: &std::path::Path) {
    for (name, bytes, code) in [
        (
            "compra.txt",
            include_bytes!("../../../../examples/whatsapp/no-reconocido.txt").as_slice(),
            "IMP_HEADER",
        ),
        ("roto.txt", b"\xff\xfe".as_slice(), "IMP_ENCODING"),
        ("chat.zip", b"PK".as_slice(), "IMP_INPUT"),
        (
            "cuenta.json",
            include_bytes!("../../../../examples/telegram/cuenta-completa.json").as_slice(),
            "IMP_JSON",
        ),
    ] {
        d.open.borrow_mut().push_back(write_file(temp, name, bytes));
        let v = c.dispatch(Action::Import {}, d);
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
}
/// Telegram se detecta por el archivo elegido, sin preguntar la fuente.
fn telegram_is_detected_from_the_file(c: &mut Controller, d: &Dialog, temp: &std::path::Path) {
    d.open.borrow_mut().push_back(write_file(
        temp,
        "result.JSON",
        include_bytes!("../../../../examples/telegram/result.json"),
    ));
    let v = run(c, Action::Import {}, d);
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
        (Profile::Telegram, Some(DateOrder::YearFirst), None, 9)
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
    let v = run(c, Action::PrepareRange { start: 2, end: 4 }, d);
    let Screen::Range { lines, .. } = v.screen else {
        panic!("Revisión del tramo")
    };
    assert_eq!(lines.len(), 3);
}
#[test]
fn imp_desktop_date_question_error_codes_and_detected_source() {
    let _serial = sealedlines_protocol::test_support::TEST_LOCK.lock();
    let temp = tempfile::tempdir().unwrap();
    let d = dialogs();
    let mut c = controller(temp.path().join("vaults"));
    unlock(&mut c, DesktopMode::Source, &d);
    ambiguous_date_is_asked_before_review(&mut c, &d, temp.path());
    unrecognised_files_have_stable_codes(&mut c, &d, temp.path());
    telegram_is_detected_from_the_file(&mut c, &d, temp.path());
}
/// La fuente emite la entrega inicial; el tique no vale dos veces. Devuelve el recibo y el archivo.
fn source_issues_initial(
    c: &mut Controller,
    d: &Dialog,
    temp: &std::path::Path,
) -> (String, PathBuf) {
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
    let ticket = preview_id(run(
        c,
        Action::PreviewInitial {
            label: "Redacción ficticia".into(),
            slots: vec![3],
        },
        d,
    ));
    let initial = temp.join("initial.slines");
    d.save.borrow_mut().push_back(initial.clone());
    let v = run(
        c,
        Action::Commit {
            preview_id: ticket.clone(),
            confirm_all: false,
            codes: false,
        },
        d,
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
            d
        )
        .error
        .is_some()
    );
    (id, initial)
}
/// El lector acepta la entrega sin ver lo privado y pide el 02. Devuelve el archivo de la petición.
fn viewer_accepts_and_requests(
    c: &mut Controller,
    d: &Dialog,
    temp: &std::path::Path,
    initial: PathBuf,
) -> PathBuf {
    unlock(c, DesktopMode::Viewer, d);
    d.open.borrow_mut().push_back(initial);
    let v = run(c, Action::ChooseExchange {}, d);
    let json = serde_json::to_string(&v).unwrap();
    assert!(!json.contains("Si haces"));
    assert!(!json.contains("La cita"));
    let ticket = preview_id(v);
    let v = run(c, Action::AcceptDelivery { preview_id: ticket }, d);
    let json = serde_json::to_string(&v).unwrap();
    assert!(json.contains("Si haces"));
    assert!(!json.contains("La cita"));
    assert!(!json.contains("Iris"));
    let request = temp.join("request.slines");
    d.save.borrow_mut().push_back(request.clone());
    run(
        c,
        Action::Request {
            position: 2,
            codes: false,
        },
        d,
    );
    run(c, Action::CancelRequest { position: 2 }, d);
    run(c, Action::ReactivateRequest { position: 2 }, d);
    request
}
/// La fuente aprueba la petición. Devuelve el archivo de la ampliación.
fn source_grants(
    c: &mut Controller,
    d: &Dialog,
    temp: &std::path::Path,
    request: PathBuf,
) -> PathBuf {
    unlock(c, DesktopMode::Source, d);
    d.open.borrow_mut().push_back(request);
    let ticket = preview_id(run(c, Action::ChooseExchange {}, d));
    let grant = temp.join("grant.slines");
    d.save.borrow_mut().push_back(grant.clone());
    run(
        c,
        Action::Decide {
            preview_id: ticket,
            approve: true,
            confirm_all: false,
            codes: false,
        },
        d,
    );
    grant
}
/// El lector incorpora la ampliación y, al bloquear, nada privado queda en la vista.
fn viewer_sees_the_grant_until_locked(c: &mut Controller, d: &Dialog, id: String, grant: PathBuf) {
    unlock(c, DesktopMode::Viewer, d);
    run(c, Action::OpenCase { id }, d);
    d.open.borrow_mut().push_back(grant);
    let ticket = preview_id(run(c, Action::ChooseExchange {}, d));
    let v = run(c, Action::AcceptDelivery { preview_id: ticket }, d);
    let json = serde_json::to_string(&v).unwrap();
    assert!(json.contains("Voy a denunciar"));
    assert!(!json.contains("La cita"));
    run(c, Action::Lock {}, d);
    assert!(
        !serde_json::to_string(&c.view())
            .unwrap()
            .contains("Voy a denunciar")
    );
}
#[test]
fn v02_v05_v15_desktop_controller_full_flow_and_minimal_projections() {
    let _serial = sealedlines_protocol::test_support::TEST_LOCK.lock();
    let temp = tempfile::tempdir().unwrap();
    let d = dialogs();
    let mut c = controller(temp.path().join("vaults"));
    let (id, initial) = source_issues_initial(&mut c, &d, temp.path());
    let request = viewer_accepts_and_requests(&mut c, &d, temp.path(), initial);
    let grant = source_grants(&mut c, &d, temp.path(), request);
    viewer_sees_the_grant_until_locked(&mut c, &d, id, grant);
}
#[test]
fn v18_preview_expiry_and_demo_use_real_verifier_without_persistence() {
    let _serial = sealedlines_protocol::test_support::TEST_LOCK.lock();
    let temp = tempfile::tempdir().unwrap();
    let d = dialogs();
    let root = temp.path().join("vaults");
    let mut c = controller(root.clone());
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
    c.focus.ticket.as_mut().unwrap().created = wall_now() - Duration::from_secs(121);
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
    let mut c = controller(root.clone());
    run(&mut c, Action::Demo {}, &d);
    let id = c.demo.as_ref().unwrap().viewer().receipt_id().to_owned();
    run(&mut c, Action::DemoStep { approve: true }, &d);
    let denied = run(&mut c, Action::DemoStep { approve: false }, &d);
    assert!(denied.message.contains("no se ha creado ninguna respuesta"));
    assert_eq!(c.demo.as_ref().unwrap().files().len(), 1);
    assert!(
        !serde_json::to_string(&denied)
            .unwrap()
            .contains("Voy a denunciar")
    );
    run(&mut c, Action::DemoStep { approve: true }, &d);
    run(&mut c, Action::DemoStep { approve: true }, &d);
    let before = c.demo.as_ref().unwrap().viewer().snapshot().unwrap();
    for different_receipt in [false, true] {
        let v = run(&mut c, Action::DemoCheck { different_receipt }, &d);
        assert!(v.message.contains("verificador rechazó"));
        assert_eq!(id, c.demo.as_ref().unwrap().viewer().receipt_id());
        assert_eq!(
            *before,
            *c.demo.as_ref().unwrap().viewer().snapshot().unwrap()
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
    assert_ne!(id, c.demo.as_ref().unwrap().viewer().receipt_id());
    run(&mut c, Action::Home {}, &d);
    assert!(c.demo.is_none() && !root.exists());
    assert!(controller(root.clone()).demo.is_none());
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
