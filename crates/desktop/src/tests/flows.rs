use super::*;

#[test]
fn v22_v27_role_mode_and_inactivity_clear_private_views() {
    let mut desk = Desk::memory();
    desk.unlock(DesktopMode::Viewer);
    assert!(desk.attempt(Action::Import {}).error.is_some());
    elapse(Duration::from_secs(301));
    assert!(desk.controller.view().locked);
    desk.unlock(DesktopMode::Source);
    let drafted = desk.draft_of(&["PRIVATE_SENTINEL"]);
    assert!(
        serde_json::to_string(&drafted)
            .unwrap()
            .contains("PRIVATE_SENTINEL")
    );
    desk.run(Action::SelectMode(SelectMode {
        mode: DesktopMode::Viewer,
    }));
    assert!(
        !serde_json::to_string(&desk.controller.view())
            .unwrap()
            .contains("PRIVATE_SENTINEL")
    );
    assert!(!probe::has_draft(&desk.controller));
    assert!(!probe::is_open(&desk.controller));
    assert!(serde_json::from_str::<Action>(r#"{"type":"import","path":"forbidden"}"#).is_err());
}
/// Archivo sin prueba del orden de fecha: se pregunta antes de revisar.
#[test]
fn imp_desktop_ambiguous_date_is_asked_before_review() {
    let mut desk = Desk::unlocked(DesktopMode::Source);
    desk.offer(desk.write(
        "ambigua.txt",
        include_bytes!("../../../../examples/whatsapp/fecha-ambigua.txt"),
    ));
    let view = desk.run(Action::Import {});
    assert!(matches!(
        view.screen,
        Screen::Import {
            profile: Profile::Android,
            date_order: None,
            date_by_person: false,
            date_question: Some((3, 4)),
            ..
        }
    ));
    assert_eq!(view.error_code, None);
    let view = desk.attempt(Action::PrepareRange(PrepareRange { start: 2, end: 4 }));
    assert_eq!(view.error_code, Some("IMP_DATE_ORDER"));
    assert_eq!(
        view.error.as_deref(),
        Some(ImportError::DateOrder.message())
    );
    assert!(matches!(view.screen, Screen::Import { .. }));
    let view = desk.run(Action::SetDateOrder(SetDateOrder { day_first: false }));
    assert!(matches!(
        view.screen,
        Screen::Import {
            date_order: Some(DateOrder::MonthDay),
            date_by_person: true,
            date_question: Some((3, 4)),
            ..
        }
    ));
    let view = desk.run(Action::PrepareRange(PrepareRange { start: 2, end: 4 }));
    let Screen::Range { warnings, .. } = view.screen else {
        panic!("Revisión del tramo")
    };
    assert!(
        warnings
            .iter()
            .any(|warning| warning.starts_with("Fecha ambigua"))
    );
}
/// Archivo no reconocido: código estable, frase clara y nada guardado.
#[test]
fn imp_desktop_unrecognised_files_have_stable_codes_and_save_nothing() {
    let mut desk = Desk::unlocked(DesktopMode::Source);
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
        desk.offer(desk.write(name, bytes));
        let view = desk.attempt(Action::Import {});
        assert_eq!(view.error_code, Some(code), "{name}");
        let message = view.error.unwrap();
        assert!(
            !message.contains("IMP_") && !message.contains(name),
            "{name}"
        );
    }
    let Screen::Cases { cases, .. } = desk.run(Action::List(List { page: 0 })).screen else {
        panic!("Lista de expedientes")
    };
    assert!(cases.is_empty());
}
/// Telegram se detecta por el archivo elegido, sin preguntar la fuente.
#[test]
fn imp_desktop_telegram_is_detected_from_the_file() {
    let mut desk = Desk::unlocked(DesktopMode::Source);
    desk.offer(desk.write(
        "result.JSON",
        include_bytes!("../../../../examples/telegram/result.json"),
    ));
    let view = desk.run(Action::Import {});
    let Screen::Import {
        profile,
        date_order,
        date_question,
        total,
        rows,
        ..
    } = view.screen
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
            .any(|warning| warning.starts_with("Mensaje editado"))
    );
    assert!(
        rows[6]
            .warnings
            .iter()
            .any(|warning| warning.starts_with("Mensaje reenviado"))
    );
    let view = desk.run(Action::PrepareRange(PrepareRange { start: 2, end: 4 }));
    let Screen::Range { lines, .. } = view.screen else {
        panic!("Revisión del tramo")
    };
    assert_eq!(lines.len(), 3);
}
/// La fuente emite la entrega inicial; el tique no vale dos veces. Devuelve el recibo y el archivo.
fn source_issues_initial(desk: &mut Desk) -> (String, PathBuf) {
    desk.unlock(DesktopMode::Source);
    desk.offer(desk.write(
        "android.txt",
        include_bytes!("../../../../examples/whatsapp/android.txt"),
    ));
    desk.run(Action::Import {});
    desk.run(Action::PrepareRange(PrepareRange { start: 2, end: 4 }));
    desk.run(Action::AcceptRange(AcceptRange {
        boundaries: true,
        participants: true,
        warnings: true,
    }));
    let ticket = preview_id(desk.run(Action::PreviewInitial(PreviewInitial {
        label: "Redacción ficticia".into(),
        slots: vec![3],
    })));
    let initial = desk.file("initial.slines");
    desk.save_to(initial.clone());
    let view = desk.run(Action::Commit(Commit {
        preview_id: ticket.clone(),
        confirm_all: false,
        codes: false,
    }));
    let Screen::Case { case } = view.screen else {
        panic!("Caso guardado")
    };
    let id = case.receipt_id;
    assert!(
        desk.attempt(Action::Commit(Commit {
            preview_id: ticket,
            confirm_all: false,
            codes: false
        }))
        .error
        .is_some()
    );
    (id, initial)
}
/// El lector acepta la entrega sin ver lo privado y pide el 02. Devuelve el archivo de la petición.
fn viewer_accepts_and_requests(desk: &mut Desk, initial: PathBuf) -> PathBuf {
    desk.unlock(DesktopMode::Viewer);
    desk.offer(initial);
    let view = desk.run(Action::ChooseExchange {});
    let json = serde_json::to_string(&view).unwrap();
    assert!(!json.contains("Si haces"));
    assert!(!json.contains("La cita"));
    let ticket = preview_id(view);
    let view = desk.run(Action::AcceptDelivery(AcceptDelivery {
        preview_id: ticket,
    }));
    let json = serde_json::to_string(&view).unwrap();
    assert!(json.contains("Si haces"));
    assert!(!json.contains("La cita"));
    assert!(!json.contains("Iris"));
    let position = previous_of(&view);
    let request = desk.file("request.slines");
    desk.save_to(request.clone());
    desk.run(Action::Request(Request {
        position,
        codes: false,
    }));
    desk.run(Action::CancelRequest(CancelRequest { position }));
    desk.run(Action::ReactivateRequest(ReactivateRequest { position }));
    request
}
/// La fuente aprueba la petición. Devuelve el archivo de la ampliación.
fn source_grants(desk: &mut Desk, request: PathBuf) -> PathBuf {
    desk.unlock(DesktopMode::Source);
    desk.offer(request);
    let ticket = preview_id(desk.run(Action::ChooseExchange {}));
    let grant = desk.file("grant.slines");
    desk.save_to(grant.clone());
    desk.run(Action::Decide(Decide {
        preview_id: ticket,
        approve: true,
        confirm_all: false,
        codes: false,
    }));
    grant
}
/// El lector incorpora la ampliación y, al bloquear, nada privado queda en la vista.
fn viewer_sees_the_grant_until_locked(desk: &mut Desk, id: String, grant: PathBuf) {
    desk.unlock(DesktopMode::Viewer);
    desk.run(Action::OpenCase(OpenCase { id }));
    desk.offer(grant);
    let ticket = preview_id(desk.run(Action::ChooseExchange {}));
    let view = desk.run(Action::AcceptDelivery(AcceptDelivery {
        preview_id: ticket,
    }));
    let json = serde_json::to_string(&view).unwrap();
    assert!(json.contains("Voy a denunciar"));
    assert!(!json.contains("La cita"));
    desk.run(Action::Lock {});
    assert!(
        !serde_json::to_string(&desk.controller.view())
            .unwrap()
            .contains("Voy a denunciar")
    );
}
// Cada etapa del intercambio es una prueba sobre almacenes en memoria que
// parte del estado que deja la anterior, preparado sin el controlador; la
// última lo recorre entero sobre SQLCipher y disco reales.
#[test]
fn v02_source_issues_the_initial_delivery_and_its_ticket_is_single_use() {
    let mut desk = Desk::memory();
    let (id, initial) = source_issues_initial(&mut desk);
    assert!(!id.is_empty());
    assert!(initial.is_file());
}
#[test]
fn v05_viewer_accepts_the_delivery_without_private_lines_and_requests_more() {
    let (mut desk, issued) = Desk::with_initial();
    let request = viewer_accepts_and_requests(&mut desk, issued.file);
    assert!(request.is_file());
}
#[test]
fn v05_source_grants_the_request_as_a_file() {
    let (mut desk, requested) = Desk::with_request();
    let grant = source_grants(&mut desk, requested.file);
    assert!(grant.is_file());
}
#[test]
fn v15_viewer_sees_the_grant_and_nothing_private_survives_the_lock() {
    let (mut desk, granted) = Desk::with_grant();
    viewer_sees_the_grant_until_locked(&mut desk, granted.receipt_id, granted.file);
}
#[test]
fn v02_v05_v15_full_exchange_over_real_stores() {
    let mut desk = Desk::disk();
    let (id, initial) = source_issues_initial(&mut desk);
    let request = viewer_accepts_and_requests(&mut desk, initial);
    let grant = source_grants(&mut desk, request);
    viewer_sees_the_grant_until_locked(&mut desk, id, grant);
}
/// El ejemplo usa el verificador real y no crea ningún almacén en disco.
#[test]
fn v18_demo_uses_the_real_verifier_and_creates_no_store() {
    let mut desk = Desk::disk();
    let root = desk.vaults();
    let view = desk.run(Action::Demo {});
    assert!(!root.exists());
    assert!(!serde_json::to_string(&view).unwrap().contains("La cita"));
    let preview = desk.run(Action::DemoStep(DemoStep { approve: true }));
    let Screen::Demo { lines, script, .. } = preview.screen else {
        panic!("Falta consentimiento ficticio")
    };
    // La fuente ve su tramo, sin relleno: tres mensajes contiguos del recibo.
    assert_eq!(lines.len(), 3);
    assert!(matches!(lines[0], Line::Private { position } if script.withheld == [position]));
    assert!(matches!(lines[1], Line::Revealed { position, .. } if position == script.requested));
    assert!(
        matches!(lines[2], Line::Revealed { position, .. } if position == script.delivered),
        "El mensaje entregado ya está autorizado y debe permanecer en el acumulado"
    );
    assert_eq!(
        [script.requested, script.delivered],
        [script.withheld[0] + 1, script.withheld[0] + 2]
    );
    let view = desk.run(Action::DemoStep(DemoStep { approve: true }));
    assert!(
        serde_json::to_string(&view)
            .unwrap()
            .contains("Voy a denunciar")
    );
    assert!(!root.exists());
}
#[test]
fn demo_denial_discrepancies_recipient_and_restart_are_ephemeral() {
    let mut desk = Desk::disk();
    let root = desk.vaults();
    desk.run(Action::Demo {});
    let id = probe::demo_receipt(&desk.controller);
    desk.run(Action::DemoStep(DemoStep { approve: true }));
    let denied = desk.run(Action::DemoStep(DemoStep { approve: false }));
    assert!(denied.message.contains("no se ha creado ninguna respuesta"));
    assert_eq!(probe::demo_deliveries(&desk.controller), 1);
    assert!(
        !serde_json::to_string(&denied)
            .unwrap()
            .contains("Voy a denunciar")
    );
    desk.run(Action::DemoStep(DemoStep { approve: true }));
    desk.run(Action::DemoStep(DemoStep { approve: true }));
    let before = probe::demo_snapshot(&desk.controller);
    for different_receipt in [false, true] {
        let view = desk.run(Action::DemoCheck(DemoCheck { different_receipt }));
        assert!(view.message.contains("verificador rechazó"));
        assert_eq!(id, probe::demo_receipt(&desk.controller));
        assert_eq!(before, probe::demo_snapshot(&desk.controller));
        let json = serde_json::to_string(&view).unwrap();
        assert!(json.contains("Voy a denunciar") && json.contains("Si haces eso"));
        assert!(!json.contains("La cita"));
    }
    let view = desk.run(Action::DemoRecipient {});
    let Screen::Demo {
        files: Some(files), ..
    } = view.screen
    else {
        panic!("Archivos autorizados")
    };
    assert_eq!(files.len(), 3);
    for file in files {
        read_document(Document::Envelope, file.as_bytes()).unwrap();
    }
    desk.run(Action::Demo {});
    assert_ne!(id, probe::demo_receipt(&desk.controller));
    desk.run(Action::Home {});
    assert!(!probe::has_demo(&desk.controller) && !root.exists());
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
            .map(|position| {
                if position <= shared {
                    Line::Revealed {
                        position,
                        alias: "A".into(),
                        text: "Ficticio".into(),
                    }
                } else {
                    Line::Private { position }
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
