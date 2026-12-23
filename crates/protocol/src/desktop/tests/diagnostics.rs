use super::*;

#[test]
fn diag_full_flow_one_operation_per_action_and_no_private_data() {
    const PHRASE: &str = "FRASE_CENTINELA_secreta_0001";
    const LABEL: &str = "ETIQUETA_CENTINELA_destinatario";
    const QUERY: &str = "CONSULTA_CENTINELA";
    const ROOT: &str = "RAIZ_CENTINELA_almacenes";
    const CHAT: &str = "CHAT_CENTINELA.txt";
    const OTHER_RECEIPT: &str = "RECIBO_CENTINELA_ajeno";
    let _serial = crate::test_support::TEST_LOCK.lock().unwrap();
    let temp = tempfile::tempdir().unwrap();
    let d = dialogs();
    let mut c = Controller::new(temp.path().join(ROOT));
    let mut r = Recorder::default();
    let chat = temp.path().join(CHAT);
    std::fs::write(
        &chat,
        "21/12/26, 9:14 - Aviso del sistema\n\
         21/12/26, 9:15 - ALIAS_CENTINELA_UNO: TEXTO_CENTINELA_PRIMERO del martes.\n\
         21/12/26, 9:16 - ALIAS_CENTINELA_UNO: TEXTO_CENTINELA_SEGUNDO del vertido.\n\
         21/12/26, 9:16 - ALIAS_CENTINELA_DOS: TEXTO_CENTINELA_TERCERO de mañana.\n",
    )
    .unwrap();
    let unlock_with = |r: &mut Recorder, c: &mut Controller, mode| {
        r.ok(c, Action::SelectMode { mode }, &d);
        r.ok(
            c,
            Action::Unlock {
                phrase: PHRASE.into(),
                confirmation: Some(PHRASE.into()),
            },
            &d,
        );
    };

    // Sondeo y fallos con el almacén bloqueado.
    r.ok(&mut c, Action::Status {}, &d);
    assert_eq!(
        r.act(&mut c, Action::Interact {}, &d).error.as_deref(),
        Some("Desbloquea el almacén")
    );

    // Fuente: importación, revisión, entrega inicial y reintento.
    unlock_with(&mut r, &mut c, DesktopMode::Source);
    r.ok(&mut c, Action::Interact {}, &d);
    r.ok(&mut c, Action::List { page: 0 }, &d);
    r.ok(&mut c, Action::Import {}, &d); // diálogo cancelado
    d.open.borrow_mut().push_back(chat);
    let v = r.ok(&mut c, Action::Import {}, &d);
    assert!(
        serde_json::to_string(&v)
            .unwrap()
            .contains("TEXTO_CENTINELA_PRIMERO")
    );
    r.ok(
        &mut c,
        Action::ReviewPage {
            page: 0,
            query: QUERY.into(),
        },
        &d,
    );
    // El archivo ya demuestra el orden de fecha: no se puede imponer otro.
    assert_eq!(
        r.act(&mut c, Action::SetDateOrder { day_first: false }, &d)
            .error
            .as_deref(),
        Some(ImportError::DateOrder.message())
    );
    r.ok(&mut c, Action::PrepareRange { start: 2, end: 4 }, &d);
    r.ok(
        &mut c,
        Action::AcceptRange {
            boundaries: true,
            participants: true,
            warnings: true,
        },
        &d,
    );
    assert_eq!(
        r.act(&mut c, Action::MarkBarrier { record: 1 }, &d)
            .error
            .as_deref(),
        Some("Importa una conversación")
    );
    let ticket = preview_id(r.ok(
        &mut c,
        Action::PreviewInitial {
            label: LABEL.into(),
            slots: vec![3],
        },
        &d,
    ));
    let initial = temp.path().join("initial.slines");
    d.save.borrow_mut().push_back(initial.clone());
    let case = case_of(r.ok(
        &mut c,
        Action::Commit {
            preview_id: ticket.clone(),
            confirm_all: false,
            codes: false,
        },
        &d,
    ));
    let id = case.receipt_id.clone();
    assert!(
        r.act(
            &mut c,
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
    let ticket = preview_id(r.ok(
        &mut c,
        Action::Retry {
            operation: case.operations[0].0.clone(),
        },
        &d,
    ));
    r.ok(
        &mut c,
        Action::Commit {
            preview_id: ticket,
            confirm_all: false,
            codes: false,
        },
        &d,
    ); // exportación cancelada
    r.ok(&mut c, Action::OpenCase { id: id.clone() }, &d);
    r.ok(&mut c, Action::ShareAgain {}, &d);
    r.ok(&mut c, Action::Discard {}, &d);

    // Lector: entrega inicial, petición y cotejo.
    unlock_with(&mut r, &mut c, DesktopMode::Viewer);
    d.open.borrow_mut().push_back(initial);
    let ticket = preview_id(r.ok(&mut c, Action::ChooseExchange {}, &d));
    r.ok(&mut c, Action::AcceptDelivery { preview_id: ticket }, &d);
    let request = temp.path().join("request.slines");
    d.save.borrow_mut().push_back(request.clone());
    r.ok(
        &mut c,
        Action::Request {
            position: 2,
            codes: false,
        },
        &d,
    );
    r.ok(&mut c, Action::CancelRequest { position: 2 }, &d);
    r.ok(&mut c, Action::ReactivateRequest { position: 2 }, &d);
    assert!(
        r.act(
            &mut c,
            Action::Compare {
                id: OTHER_RECEIPT.into()
            },
            &d
        )
        .error
        .is_some()
    );
    r.ok(&mut c, Action::Compare { id: id.clone() }, &d);

    // Fuente: decisión sobre la petición.
    unlock_with(&mut r, &mut c, DesktopMode::Source);
    d.open.borrow_mut().push_back(request);
    let ticket = preview_id(r.ok(&mut c, Action::ChooseExchange {}, &d));
    let grant = temp.path().join("grant.slines");
    d.save.borrow_mut().push_back(grant.clone());
    r.ok(
        &mut c,
        Action::Decide {
            preview_id: ticket,
            approve: true,
            confirm_all: false,
            codes: false,
        },
        &d,
    );

    // Lector: ampliación, borrado y bloqueo.
    unlock_with(&mut r, &mut c, DesktopMode::Viewer);
    r.ok(&mut c, Action::OpenCase { id: id.clone() }, &d);
    d.open.borrow_mut().push_back(grant);
    let ticket = preview_id(r.ok(&mut c, Action::ChooseExchange {}, &d));
    let v = r.ok(&mut c, Action::AcceptDelivery { preview_id: ticket }, &d);
    assert!(
        serde_json::to_string(&v)
            .unwrap()
            .contains("TEXTO_CENTINELA_SEGUNDO")
    );
    // Lector de códigos: se abre, recibe una imagen sin códigos y se cierra.
    r.ok(&mut c, Action::ScanStart {}, &d);
    r.ok(&mut c, blank_frame(), &d);
    r.ok(&mut c, Action::ScanCancel {}, &d);
    assert_eq!(
        r.act(&mut c, Action::CodesDone {}, &d).error.as_deref(),
        Some("No hay códigos en pantalla")
    );
    r.ok(&mut c, Action::Delete { confirmed: true }, &d);
    r.ok(&mut c, Action::Lock {}, &d);

    // Ejemplo ficticio.
    r.ok(&mut c, Action::Demo {}, &d);
    r.ok(&mut c, Action::DemoStep { approve: true }, &d);
    r.ok(&mut c, Action::DemoStep { approve: true }, &d);
    r.ok(
        &mut c,
        Action::DemoCheck {
            different_receipt: false,
        },
        &d,
    );
    r.ok(&mut c, Action::DemoRecipient {}, &d);
    r.ok(&mut c, Action::Home {}, &d);

    // Borrado de pánico de todo lo anterior.
    r.ok(
        &mut c,
        Action::Panic {
            scope: WipeScope::All,
            confirmed: true,
        },
        &d,
    );

    // (a) Todas las acciones han pasado por el contrato de operación, salvo
    // las dos de la frase de coacción, que no dejan constancia a propósito.
    let expected: BTreeSet<String> = ACTIONS
        .iter()
        .map(|(tag, json)| (serde_json::from_str::<Action>(json).unwrap(), *tag))
        .filter(|(action, _)| !action.is_unlogged())
        .map(|(_, tag)| tag.to_owned())
        .collect();
    assert_eq!(expected.len(), ACTIONS.len() - 2);
    assert_eq!(r.operations, expected);

    // Transiciones del controlador presentes en el flujo.
    for name in [
        "session.select_mode",
        "session.guard_denied",
        "vault.unlock_requested",
        "vault.lock",
        "import.started",
        "import.review_page",
        "import.range_accepted",
        "consent.ticket_issued",
        "consent.ticket_rejected",
        "consent.decided",
        "exchange.opened",
        "delivery.accepted",
        "delivery.export_result",
        "request.created",
        "request.cancelled",
        "request.reactivated",
        "receipt.compared",
        "case.deleted",
        "codes.scan_started",
        "codes.scan_cancelled",
        "demo.started",
        "demo.step",
        "demo.check",
        "demo.recipient",
    ] {
        assert!(!named(&r.events, name).is_empty(), "falta {name}");
    }
    let results = |name: &str, field: &str| -> Vec<String> {
        named(&r.events, name)
            .iter()
            .map(|e| e[field].to_string())
            .collect()
    };
    assert_eq!(
        results("import.started", "result"),
        ["\"cancelled\"", "\"selected\""]
    );
    assert_eq!(results("import.range_accepted", "rows"), ["3"]);
    assert_eq!(
        results("exchange.opened", "kind"),
        ["\"initial\"", "\"request\"", "\"grant\""]
    );
    assert_eq!(
        results("delivery.export_result", "result"),
        ["\"written\"", "\"cancelled\"", "\"written\"", "\"written\""]
    );
    assert_eq!(
        results("delivery.accepted", "result"),
        ["\"applied\"", "\"applied\""]
    );
    assert_eq!(results("delivery.accepted", "count"), ["1", "1"]);
    assert_eq!(results("case.deleted", "confirmed"), ["true"]);
    assert!(named(&r.events, "demo.verifier_accepted_tampered").is_empty());

    // (f) Nada privado en ningún evento, propio o de las capas inferiores.
    let all: String = r.events.iter().map(|e| format!("{e}\n")).collect();
    let root = temp.path().to_string_lossy().into_owned();
    let mut forbidden: Vec<String> = [
        PHRASE,
        LABEL,
        QUERY,
        ROOT,
        CHAT,
        OTHER_RECEIPT,
        "CENTINELA",
        "Aviso del sistema",
        "del martes",
        "del vertido",
        "de mañana",
        "Si haces eso",
        "Voy a denunciar",
        "Ejemplo ficticio",
        "initial.slines",
        "request.slines",
        "grant.slines",
        "source.db",
        "viewer.db",
    ]
    .map(String::from)
    .to_vec();
    forbidden.push(root.clone());
    forbidden.extend(
        temp.path()
            .components()
            .filter_map(|part| part.as_os_str().to_str())
            .filter(|part| part.len() >= 6)
            .map(String::from),
    );
    r.ids.sort();
    r.ids.dedup();
    assert!(
        r.ids.len() >= 8,
        "identificadores recogidos: {}",
        r.ids.len()
    );
    // La salida de la entrega inicial se llama siempre "initial": es una
    // palabra fija del formato, no un identificador.
    r.ids.retain(|id| id != "initial");
    assert!(r.ids.iter().all(|id| id.len() >= 16));
    forbidden.extend(r.ids.iter().cloned());
    for secret in &forbidden {
        assert!(!all.contains(secret.as_str()), "fuga en el diagnóstico");
    }
    assert!(!all.contains("[redacted]"), "campo o valor no admitido");
    for event in &r.events {
        assert!(event["event_name"].is_string(), "{event}");
        assert!(event["message"].is_string(), "{event}");
    }
}

#[test]
fn diag_failures_record_error_code_and_keep_user_text() {
    let _serial = crate::test_support::TEST_LOCK.lock().unwrap();
    let temp = tempfile::tempdir().unwrap();
    let d = dialogs();
    let mut c = Controller::new(temp.path().join("vaults"));
    let check = |c: &mut Controller, action: Action, code: &str, text: &str| {
        let name = action.name();
        let (view, events) = capture(|| c.dispatch(action, &d));
        assert_eq!(view.error.as_deref(), Some(text), "{name}");
        let done = named(&events, "operation.completed");
        assert_eq!(done.len(), 1, "{name}");
        assert_eq!(done[0]["operation"], name);
        assert_eq!(done[0]["outcome"], "error", "{name}");
        assert_eq!(done[0]["error_code"], code, "{name}");
        assert_eq!(done[0]["level"], "WARN", "{name}");
        assert!(!serde_json::to_string(&events).unwrap().contains(text));
        events
    };
    let events = check(
        &mut c,
        Action::List { page: 0 },
        "UI_LOCKED",
        "Desbloquea el almacén",
    );
    let denied = named(&events, "session.guard_denied");
    assert_eq!(denied.len(), 1);
    assert_eq!(denied[0]["reason"], "locked");
    assert_eq!(denied[0]["level"], "DEBUG");
    check(
        &mut c,
        Action::Unlock {
            phrase: "frase sintética de pruebas desktop".into(),
            confirmation: None,
        },
        "UI_MODE",
        "Elige un modo",
    );
    run(
        &mut c,
        Action::SelectMode {
            mode: DesktopMode::Viewer,
        },
        &d,
    );
    check(
        &mut c,
        Action::Unlock {
            phrase: "frase sintética de pruebas desktop".into(),
            confirmation: None,
        },
        "UI_CONFIRMATION",
        "Repite la frase para crear el almacén",
    );
    check(
        &mut c,
        Action::Unlock {
            phrase: "corta".into(),
            confirmation: Some("corta".into()),
        },
        "VAULT_PHRASE",
        "Revisa la frase y su confirmación (15 caracteres a 512 bytes)",
    );
    unlock(&mut c, DesktopMode::Viewer, &d);
    let events = check(
        &mut c,
        Action::Import {},
        "UI_MODE",
        "Esta operación pertenece al otro modo",
    );
    assert_eq!(
        named(&events, "session.guard_denied")[0]["reason"],
        "wrong_mode"
    );
    check(
        &mut c,
        Action::Compare { id: "x".into() },
        "UI_STATE",
        "Abre un expediente",
    );
    check(
        &mut c,
        Action::Delete { confirmed: true },
        "UI_STATE",
        "Abre un expediente",
    );
    check(
        &mut c,
        Action::DemoStep { approve: true },
        "UI_STATE",
        "Abre el ejemplo ficticio",
    );
    unlock(&mut c, DesktopMode::Source, &d);
    check(
        &mut c,
        Action::AcceptRange {
            boundaries: true,
            participants: false,
            warnings: true,
        },
        "UI_CONFIRMATION",
        "Confirma los límites, participantes y advertencias",
    );
    check(
        &mut c,
        Action::ReviewPage {
            page: usize::MAX,
            query: String::new(),
        },
        "UI_STATE",
        "Importa una conversación",
    );
    // Un TXT ilegible conserva el código tipado de la capa de importación.
    let broken = temp.path().join("roto.txt");
    std::fs::write(&broken, [0xff, 0xfe, 0x00]).unwrap();
    d.open.borrow_mut().push_back(broken);
    let (view, events) = capture(|| c.dispatch(Action::Import {}, &d));
    let code = named(&events, "operation.completed")[0]["error_code"]
        .as_str()
        .unwrap()
        .to_owned();
    assert!(code.starts_with("IMP_") || code == "APP_INPUT", "{code}");
    assert!(view.error.is_some());
}

#[test]
fn diag_polling_is_silent_at_info_level() {
    let _serial = crate::test_support::TEST_LOCK.lock().unwrap();
    let temp = tempfile::tempdir().unwrap();
    let d = dialogs();
    let mut c = Controller::new(temp.path().join("vaults"));
    let config = Config {
        level: LevelFilter::INFO,
        format: Format::Json,
        burst: u32::MAX,
        ..Config::default()
    };
    let poll = |c: &mut Controller| {
        capture_lines(&config, || {
            for _ in 0..50 {
                assert!(c.dispatch(Action::Status {}, &d).error.is_none());
                c.view();
                c.dispatch(Action::Interact {}, &d);
            }
            // El adaptador bloquea de forma redundante desde varios hilos.
            if c.vault.is_none() {
                c.lock();
                c.lock();
            }
        })
        .1
    };
    assert_eq!(poll(&mut c), "", "bloqueado");
    unlock(&mut c, DesktopMode::Source, &d);
    assert_eq!(poll(&mut c), "", "desbloqueado");
    // Las imágenes de la cámara llegan varias veces por segundo: tampoco
    // dejan líneas, ni siquiera cuando no contienen un código.
    c.dispatch(Action::ScanStart {}, &d);
    let ((), lines) = capture_lines(&config, || {
        for _ in 0..50 {
            assert!(c.dispatch(blank_frame(), &d).error.is_none());
        }
    });
    assert_eq!(lines, "", "lector");
    c.dispatch(Action::ScanCancel {}, &d);
    // A nivel TRACE el sondeo sí deja su operación, para depurar.
    let (_, events) = capture(|| c.dispatch(Action::Status {}, &d));
    let done = named(&events, "operation.completed");
    assert_eq!(done.len(), 1);
    assert_eq!(done[0]["operation"], "status");
    assert_eq!(done[0]["level"], "TRACE");
    // Una acción real sí aparece a nivel INFO, una sola vez.
    let ((), lines) = capture_lines(&config, || {
        c.dispatch(Action::List { page: 0 }, &d);
    });
    assert_eq!(lines.lines().count(), 1, "{lines}");
    assert!(lines.contains(r#""operation":"list""#) && lines.contains(r#""level":"INFO""#));
}

#[test]
fn diag_auto_lock_and_redundant_lock_events() {
    let _serial = crate::test_support::TEST_LOCK.lock().unwrap();
    let temp = tempfile::tempdir().unwrap();
    let d = dialogs();
    let mut c = Controller::new(temp.path().join("vaults"));
    // Inactividad detectada por el hilo de vigilancia (`view`).
    unlock(&mut c, DesktopMode::Source, &d);
    c.last_activity = SystemTime::now() - Duration::from_secs(301);
    let (view, events) = capture(|| {
        let view = c.view();
        c.view();
        c.lock();
        view
    });
    assert!(view.locked);
    let auto = named(&events, "session.auto_lock");
    assert_eq!(auto.len(), 1);
    assert_eq!(auto[0]["reason"], "idle");
    assert_eq!(auto[0]["level"], "INFO");
    let lock = named(&events, "vault.lock");
    assert_eq!(lock.len(), 1, "solo cuando había un almacén abierto");
    assert_eq!(lock[0]["mode"], "source");
    assert_eq!(lock[0]["level"], "DEBUG");
    // El reloj retrocede: se detecta dentro de una acción y es un aviso.
    unlock(&mut c, DesktopMode::Viewer, &d);
    c.last_activity = SystemTime::now() + Duration::from_secs(3600);
    let (view, events) = capture(|| c.dispatch(Action::Status {}, &d));
    assert!(view.locked && view.error.is_none());
    let auto = named(&events, "session.auto_lock");
    assert_eq!(auto.len(), 1);
    assert_eq!(auto[0]["reason"], "clock");
    assert_eq!(auto[0]["level"], "WARN");
    assert_eq!(auto[0]["operation"], "status");
    assert_eq!(named(&events, "vault.lock")[0]["mode"], "viewer");
    // Bloqueo pedido por el usuario: transición sin bloqueo automático.
    unlock(&mut c, DesktopMode::Viewer, &d);
    let (_, events) = capture(|| c.dispatch(Action::Lock {}, &d));
    assert_eq!(named(&events, "vault.lock").len(), 1);
    assert!(named(&events, "session.auto_lock").is_empty());
    let (_, events) = capture(|| c.dispatch(Action::Lock {}, &d));
    assert!(named(&events, "vault.lock").is_empty());
}
