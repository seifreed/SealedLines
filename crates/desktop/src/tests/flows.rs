use super::*;

#[test]
fn v22_v27_role_mode_and_inactivity_clear_private_views() {
    let d = dialogs();
    let mut c = controller();
    unlock(&mut c, DesktopMode::Viewer, &d);
    assert!(c.dispatch(Action::Import {}, &d).error.is_some());
    elapse(Duration::from_secs(301));
    assert!(c.view().locked);
    unlock(&mut c, DesktopMode::Source, &d);
    let drafted = draft_of(&mut c, &d, &["PRIVATE_SENTINEL"]);
    assert!(
        serde_json::to_string(&drafted)
            .unwrap()
            .contains("PRIVATE_SENTINEL")
    );
    run(
        &mut c,
        Action::SelectMode(SelectMode {
            mode: DesktopMode::Viewer,
        }),
        &d,
    );
    assert!(
        !serde_json::to_string(&c.view())
            .unwrap()
            .contains("PRIVATE_SENTINEL")
    );
    assert!(!probe::has_draft(&c));
    assert!(!probe::is_open(&c));
    assert!(serde_json::from_str::<Action>(r#"{"type":"import","path":"forbidden"}"#).is_err());
}
fn write_file(temp: &std::path::Path, name: &str, bytes: &[u8]) -> PathBuf {
    let path = temp.join(name);
    std::fs::write(&path, bytes).unwrap();
    path
}
/// Archivo sin prueba del orden de fecha: se pregunta antes de revisar.
#[test]
fn imp_desktop_ambiguous_date_is_asked_before_review() {
    let mut desk = Desk::unlocked(DesktopMode::Source);
    let (c, d, temp) = desk.parts();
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
    let v = c.dispatch(Action::PrepareRange(PrepareRange { start: 2, end: 4 }), d);
    assert_eq!(v.error_code, Some("IMP_DATE_ORDER"));
    assert_eq!(v.error.as_deref(), Some(ImportError::DateOrder.message()));
    assert!(matches!(v.screen, Screen::Import { .. }));
    let v = run(
        c,
        Action::SetDateOrder(SetDateOrder { day_first: false }),
        d,
    );
    assert!(matches!(
        v.screen,
        Screen::Import {
            date_order: Some(DateOrder::MonthDay),
            date_by_person: true,
            date_question: Some((3, 4)),
            ..
        }
    ));
    let v = run(
        c,
        Action::PrepareRange(PrepareRange { start: 2, end: 4 }),
        d,
    );
    let Screen::Range { warnings, .. } = v.screen else {
        panic!("Revisión del tramo")
    };
    assert!(warnings.iter().any(|w| w.starts_with("Fecha ambigua")));
}
/// Archivo no reconocido: código estable, frase clara y nada guardado.
#[test]
fn imp_desktop_unrecognised_files_have_stable_codes_and_save_nothing() {
    let mut desk = Desk::unlocked(DesktopMode::Source);
    let (c, d, temp) = desk.parts();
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
    let Screen::Cases { cases, .. } = run(c, Action::List(List { page: 0 }), d).screen else {
        panic!("Lista de expedientes")
    };
    assert!(cases.is_empty());
}
/// Telegram se detecta por el archivo elegido, sin preguntar la fuente.
#[test]
fn imp_desktop_telegram_is_detected_from_the_file() {
    let mut desk = Desk::unlocked(DesktopMode::Source);
    let (c, d, temp) = desk.parts();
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
    let v = run(
        c,
        Action::PrepareRange(PrepareRange { start: 2, end: 4 }),
        d,
    );
    let Screen::Range { lines, .. } = v.screen else {
        panic!("Revisión del tramo")
    };
    assert_eq!(lines.len(), 3);
}
/// La fuente emite la entrega inicial; el tique no vale dos veces. Devuelve el recibo y el archivo.
fn source_issues_initial(
    c: &mut Controller,
    d: &Dialog,
    temp: &std::path::Path,
) -> (String, PathBuf) {
    unlock(c, DesktopMode::Source, d);
    d.open.borrow_mut().push_back(write_file(
        temp,
        "android.txt",
        include_bytes!("../../../../examples/whatsapp/android.txt"),
    ));
    run(c, Action::Import {}, d);
    run(
        c,
        Action::PrepareRange(PrepareRange { start: 2, end: 4 }),
        d,
    );
    run(
        c,
        Action::AcceptRange(AcceptRange {
            boundaries: true,
            participants: true,
            warnings: true,
        }),
        d,
    );
    let ticket = preview_id(run(
        c,
        Action::PreviewInitial(PreviewInitial {
            label: "Redacción ficticia".into(),
            slots: vec![3],
        }),
        d,
    ));
    let initial = temp.join("initial.slines");
    d.save.borrow_mut().push_back(initial.clone());
    let v = run(
        c,
        Action::Commit(Commit {
            preview_id: ticket.clone(),
            confirm_all: false,
            codes: false,
        }),
        d,
    );
    let Screen::Case { case } = v.screen else {
        panic!("Caso guardado")
    };
    let id = case.receipt_id;
    assert!(
        c.dispatch(
            Action::Commit(Commit {
                preview_id: ticket,
                confirm_all: false,
                codes: false
            }),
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
    let v = run(
        c,
        Action::AcceptDelivery(AcceptDelivery { preview_id: ticket }),
        d,
    );
    let json = serde_json::to_string(&v).unwrap();
    assert!(json.contains("Si haces"));
    assert!(!json.contains("La cita"));
    assert!(!json.contains("Iris"));
    let request = temp.join("request.slines");
    d.save.borrow_mut().push_back(request.clone());
    run(
        c,
        Action::Request(Request {
            position: 2,
            codes: false,
        }),
        d,
    );
    run(c, Action::CancelRequest(CancelRequest { position: 2 }), d);
    run(
        c,
        Action::ReactivateRequest(ReactivateRequest { position: 2 }),
        d,
    );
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
        Action::Decide(Decide {
            preview_id: ticket,
            approve: true,
            confirm_all: false,
            codes: false,
        }),
        d,
    );
    grant
}
/// El lector incorpora la ampliación y, al bloquear, nada privado queda en la vista.
fn viewer_sees_the_grant_until_locked(c: &mut Controller, d: &Dialog, id: String, grant: PathBuf) {
    unlock(c, DesktopMode::Viewer, d);
    run(c, Action::OpenCase(OpenCase { id }), d);
    d.open.borrow_mut().push_back(grant);
    let ticket = preview_id(run(c, Action::ChooseExchange {}, d));
    let v = run(
        c,
        Action::AcceptDelivery(AcceptDelivery { preview_id: ticket }),
        d,
    );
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
// Cada etapa del intercambio es una prueba sobre almacenes en memoria, con
// las etapas anteriores como preparación; la última lo recorre entero sobre
// SQLCipher y disco reales.
#[test]
fn v02_source_issues_the_initial_delivery_and_its_ticket_is_single_use() {
    let mut desk = Desk::memory();
    let (c, d, temp) = desk.parts();
    let (id, initial) = source_issues_initial(c, d, temp);
    assert!(!id.is_empty());
    assert!(initial.is_file());
}
#[test]
fn v05_viewer_accepts_the_delivery_without_private_lines_and_requests_more() {
    let mut desk = Desk::memory();
    let (c, d, temp) = desk.parts();
    let (_, initial) = source_issues_initial(c, d, temp);
    let request = viewer_accepts_and_requests(c, d, temp, initial);
    assert!(request.is_file());
}
#[test]
fn v05_source_grants_the_request_as_a_file() {
    let mut desk = Desk::memory();
    let (c, d, temp) = desk.parts();
    let (_, initial) = source_issues_initial(c, d, temp);
    let request = viewer_accepts_and_requests(c, d, temp, initial);
    let grant = source_grants(c, d, temp, request);
    assert!(grant.is_file());
}
#[test]
fn v15_viewer_sees_the_grant_and_nothing_private_survives_the_lock() {
    let mut desk = Desk::memory();
    let (c, d, temp) = desk.parts();
    let (id, initial) = source_issues_initial(c, d, temp);
    let request = viewer_accepts_and_requests(c, d, temp, initial);
    let grant = source_grants(c, d, temp, request);
    viewer_sees_the_grant_until_locked(c, d, id, grant);
}
#[test]
fn v02_v05_v15_full_exchange_over_real_stores() {
    let mut desk = Desk::disk();
    let (c, d, temp) = desk.parts();
    let (id, initial) = source_issues_initial(c, d, temp);
    let request = viewer_accepts_and_requests(c, d, temp, initial);
    let grant = source_grants(c, d, temp, request);
    viewer_sees_the_grant_until_locked(c, d, id, grant);
}
#[test]
fn v18_preview_expiry_and_demo_use_real_verifier_without_persistence() {
    let _serial = sealedlines_store::test_support::TEST_LOCK.lock();
    let temp = tempfile::tempdir().unwrap();
    let d = dialogs();
    let root = temp.path().join("vaults");
    let mut c = disk_controller(root.clone());
    let view = run(&mut c, Action::Demo {}, &d);
    assert!(!root.exists());
    assert!(!serde_json::to_string(&view).unwrap().contains("La cita"));
    let preview = run(&mut c, Action::DemoStep(DemoStep { approve: true }), &d);
    let Screen::Demo { lines, .. } = preview.screen else {
        panic!("Falta consentimiento ficticio")
    };
    assert!(matches!(lines[0], Line::Private { position: 1 }));
    assert!(matches!(lines[1], Line::Revealed { position: 2, .. }));
    assert!(
        matches!(lines[2], Line::Revealed { position: 3, .. }),
        "El 03 ya está autorizado y debe permanecer en el acumulado"
    );
    let view = run(&mut c, Action::DemoStep(DemoStep { approve: true }), &d);
    assert!(
        serde_json::to_string(&view)
            .unwrap()
            .contains("Voy a denunciar")
    );
    assert!(!root.exists());
    unlock(&mut c, DesktopMode::Source, &d);
    draft_of(&mut c, &d, &["Ficticio"]);
    let id = preview_id(run(
        &mut c,
        Action::PreviewInitial(PreviewInitial {
            label: "Ejemplo".into(),
            slots: vec![1],
        }),
        &d,
    ));
    elapse(Duration::from_secs(121));
    assert!(
        c.dispatch(
            Action::Commit(Commit {
                preview_id: id,
                confirm_all: true,
                codes: false
            }),
            &d
        )
        .error
        .is_some()
    );
    assert!(probe::store(&mut c).list_cases(0).unwrap().is_empty());
}
#[test]
fn demo_denial_discrepancies_recipient_and_restart_are_ephemeral() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("sin-almacen");
    let d = dialogs();
    let mut c = disk_controller(root.clone());
    run(&mut c, Action::Demo {}, &d);
    let id = probe::demo_receipt(&c);
    run(&mut c, Action::DemoStep(DemoStep { approve: true }), &d);
    let denied = run(&mut c, Action::DemoStep(DemoStep { approve: false }), &d);
    assert!(denied.message.contains("no se ha creado ninguna respuesta"));
    assert_eq!(probe::demo_deliveries(&c), 1);
    assert!(
        !serde_json::to_string(&denied)
            .unwrap()
            .contains("Voy a denunciar")
    );
    run(&mut c, Action::DemoStep(DemoStep { approve: true }), &d);
    run(&mut c, Action::DemoStep(DemoStep { approve: true }), &d);
    let before = probe::demo_snapshot(&c);
    for different_receipt in [false, true] {
        let v = run(
            &mut c,
            Action::DemoCheck(DemoCheck { different_receipt }),
            &d,
        );
        assert!(v.message.contains("verificador rechazó"));
        assert_eq!(id, probe::demo_receipt(&c));
        assert_eq!(before, probe::demo_snapshot(&c));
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
    assert_ne!(id, probe::demo_receipt(&c));
    run(&mut c, Action::Home {}, &d);
    assert!(!probe::has_demo(&c) && !root.exists());
    assert!(!probe::has_demo(&disk_controller(root.clone())));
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
        assert_eq!(report.total, usize::from(total));
        assert_eq!(report.shared, usize::from(shared));
        assert_eq!(report.private, usize::from(total - shared));
        assert_eq!(report.private_percent, expected);
    }
}
