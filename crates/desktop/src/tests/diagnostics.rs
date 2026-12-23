use super::*;

// Centinelas del flujo completo: nada de esto puede salir en el diagnóstico.
const PHRASE: &str = "FRASE_CENTINELA_secreta_0001";
const LABEL: &str = "ETIQUETA_CENTINELA_destinatario";
const QUERY: &str = "CONSULTA_CENTINELA";
const ROOT: &str = "RAIZ_CENTINELA_almacenes";
const CHAT: &str = "CHAT_CENTINELA.txt";
const OTHER_RECEIPT: &str = "RECIBO_CENTINELA_ajeno";

fn unlock_with(r: &mut Recorder, c: &mut Controller, d: &Dialog, mode: DesktopMode) {
    r.ok(c, Action::SelectMode(SelectMode { mode }), d);
    r.ok(
        c,
        Action::Unlock(Unlock {
            phrase: secret(PHRASE),
            confirmation: Some(secret(PHRASE)),
        }),
        d,
    );
}
/// Sondeo y fallos con el almacén bloqueado.
fn locked_polling_and_refusal(r: &mut Recorder, c: &mut Controller, d: &Dialog) {
    r.ok(c, Action::Status {}, d);
    assert_eq!(
        r.act(c, Action::Interact {}, d).error.as_deref(),
        Some("Desbloquea el almacén")
    );
}
/// Fuente: importación y revisión hasta congelar el tramo.
fn source_imports_and_reviews(r: &mut Recorder, c: &mut Controller, d: &Dialog, chat: PathBuf) {
    unlock_with(r, c, d, DesktopMode::Source);
    r.ok(c, Action::Interact {}, d);
    r.ok(c, Action::List(List { page: 0 }), d);
    r.ok(c, Action::Import {}, d); // diálogo cancelado
    d.open.borrow_mut().push_back(chat);
    let v = r.ok(c, Action::Import {}, d);
    assert!(
        serde_json::to_string(&v)
            .unwrap()
            .contains("TEXTO_CENTINELA_PRIMERO")
    );
    r.ok(
        c,
        Action::ReviewPage(ReviewPage {
            page: 0,
            query: QUERY.into(),
        }),
        d,
    );
    // El archivo ya demuestra el orden de fecha: no se puede imponer otro.
    assert_eq!(
        r.act(
            c,
            Action::SetDateOrder(SetDateOrder { day_first: false }),
            d
        )
        .error
        .as_deref(),
        Some(ImportError::DateOrder.message())
    );
    r.ok(
        c,
        Action::PrepareRange(PrepareRange { start: 2, end: 4 }),
        d,
    );
    r.ok(
        c,
        Action::AcceptRange(AcceptRange {
            boundaries: true,
            participants: true,
            warnings: true,
        }),
        d,
    );
    assert_eq!(
        r.act(c, Action::MarkBarrier(MarkBarrier { record: 1 }), d)
            .error
            .as_deref(),
        Some("Importa una conversación")
    );
}
/// Fuente: entrega inicial, tique gastado, reintento cancelado y descarte. Devuelve el recibo y el archivo.
fn source_issues_and_retries(
    r: &mut Recorder,
    c: &mut Controller,
    d: &Dialog,
    temp: &std::path::Path,
) -> (String, PathBuf) {
    let ticket = preview_id(r.ok(
        c,
        Action::PreviewInitial(PreviewInitial {
            label: LABEL.into(),
            slots: vec![3],
        }),
        d,
    ));
    let initial = temp.join("initial.slines");
    d.save.borrow_mut().push_back(initial.clone());
    let case = case_of(r.ok(
        c,
        Action::Commit(Commit {
            preview_id: ticket.clone(),
            confirm_all: false,
            codes: false,
        }),
        d,
    ));
    let id = case.receipt_id.clone();
    assert!(
        r.act(
            c,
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
    let ticket = preview_id(r.ok(
        c,
        Action::Retry(Retry {
            operation: case.operations[0].0.clone(),
        }),
        d,
    ));
    r.ok(
        c,
        Action::Commit(Commit {
            preview_id: ticket,
            confirm_all: false,
            codes: false,
        }),
        d,
    ); // exportación cancelada
    r.ok(c, Action::OpenCase(OpenCase { id: id.clone() }), d);
    r.ok(c, Action::ShareAgain {}, d);
    r.ok(c, Action::Discard {}, d);
    (id, initial)
}
/// Lector: entrega inicial, petición y cotejo. Devuelve el archivo de la petición.
fn viewer_accepts_requests_and_compares(
    r: &mut Recorder,
    c: &mut Controller,
    d: &Dialog,
    temp: &std::path::Path,
    initial: PathBuf,
    id: &str,
) -> PathBuf {
    unlock_with(r, c, d, DesktopMode::Viewer);
    d.open.borrow_mut().push_back(initial);
    let ticket = preview_id(r.ok(c, Action::ChooseExchange {}, d));
    r.ok(
        c,
        Action::AcceptDelivery(AcceptDelivery { preview_id: ticket }),
        d,
    );
    let request = temp.join("request.slines");
    d.save.borrow_mut().push_back(request.clone());
    r.ok(
        c,
        Action::Request(Request {
            position: 2,
            codes: false,
        }),
        d,
    );
    r.ok(c, Action::CancelRequest(CancelRequest { position: 2 }), d);
    r.ok(
        c,
        Action::ReactivateRequest(ReactivateRequest { position: 2 }),
        d,
    );
    assert!(
        r.act(
            c,
            Action::Compare(Compare {
                id: OTHER_RECEIPT.into()
            }),
            d
        )
        .error
        .is_some()
    );
    r.ok(c, Action::Compare(Compare { id: id.to_owned() }), d);
    request
}
/// Fuente: decisión sobre la petición. Devuelve el archivo de la ampliación.
fn source_decides(
    r: &mut Recorder,
    c: &mut Controller,
    d: &Dialog,
    temp: &std::path::Path,
    request: PathBuf,
) -> PathBuf {
    unlock_with(r, c, d, DesktopMode::Source);
    d.open.borrow_mut().push_back(request);
    let ticket = preview_id(r.ok(c, Action::ChooseExchange {}, d));
    let grant = temp.join("grant.slines");
    d.save.borrow_mut().push_back(grant.clone());
    r.ok(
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
/// Lector: ampliación, lector de códigos, borrado y bloqueo.
fn viewer_incorporates_scans_deletes_and_locks(
    r: &mut Recorder,
    c: &mut Controller,
    d: &Dialog,
    id: &str,
    grant: PathBuf,
) {
    unlock_with(r, c, d, DesktopMode::Viewer);
    r.ok(c, Action::OpenCase(OpenCase { id: id.to_owned() }), d);
    d.open.borrow_mut().push_back(grant);
    let ticket = preview_id(r.ok(c, Action::ChooseExchange {}, d));
    let v = r.ok(
        c,
        Action::AcceptDelivery(AcceptDelivery { preview_id: ticket }),
        d,
    );
    assert!(
        serde_json::to_string(&v)
            .unwrap()
            .contains("TEXTO_CENTINELA_SEGUNDO")
    );
    // Lector de códigos: se abre, recibe una imagen sin códigos y se cierra.
    r.ok(c, Action::ScanStart {}, d);
    r.ok(c, blank_frame(), d);
    r.ok(c, Action::ScanCancel {}, d);
    assert_eq!(
        r.act(c, Action::CodesDone {}, d).error.as_deref(),
        Some("No hay códigos en pantalla")
    );
    r.ok(c, Action::Delete(Delete { confirmed: true }), d);
    r.ok(c, Action::Lock {}, d);
}
/// Ejemplo ficticio y borrado de pánico de todo lo anterior.
fn demo_and_panic(r: &mut Recorder, c: &mut Controller, d: &Dialog) {
    r.ok(c, Action::Demo {}, d);
    r.ok(c, Action::DemoStep(DemoStep { approve: true }), d);
    r.ok(c, Action::DemoStep(DemoStep { approve: true }), d);
    r.ok(
        c,
        Action::DemoCheck(DemoCheck {
            different_receipt: false,
        }),
        d,
    );
    r.ok(c, Action::DemoRecipient {}, d);
    r.ok(c, Action::Home {}, d);

    // Borrado de pánico de todo lo anterior.
    r.ok(
        c,
        Action::Panic(Panic {
            scope: WipeScope::All,
            confirmed: true,
        }),
        d,
    );
}
/// (a) Todas las acciones han pasado por el contrato de operación, salvo las dos de la frase de coacción, que no dejan constancia a propósito.
fn assert_every_action_was_an_operation(r: &Recorder) {
    let expected: BTreeSet<String> = ACTIONS
        .iter()
        .map(|(tag, json)| (serde_json::from_str::<Action>(json).unwrap(), *tag))
        .filter(|(action, _)| !action.is_unlogged())
        .map(|(_, tag)| tag.to_owned())
        .collect();
    assert_eq!(expected.len(), ACTIONS.len() - 2);
    assert_eq!(r.operations, expected);
}
/// Transiciones del controlador presentes en el flujo.
fn assert_controller_transitions(r: &Recorder) {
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
}
/// (f) Nada privado en ningún evento, propio o de las capas inferiores.
fn assert_nothing_private(r: &mut Recorder, temp: &std::path::Path) {
    let all: String = r.events.iter().map(|e| format!("{e}\n")).collect();
    let root = temp.to_string_lossy().into_owned();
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
        temp.components()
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

/// Recorre la aplicación entera sobre SQLCipher y disco reales, con cada
/// acción grabada. Devuelve la grabación y el directorio de sus archivos.
fn recorded_full_flow() -> (Recorder, tempfile::TempDir) {
    let _serial = sealedlines_store::test_support::TEST_LOCK.lock();
    let temp = tempfile::tempdir().unwrap();
    let d = dialogs();
    let mut c = disk_controller(temp.path().join(ROOT));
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
    locked_polling_and_refusal(&mut r, &mut c, &d);
    source_imports_and_reviews(&mut r, &mut c, &d, chat);
    let (id, initial) = source_issues_and_retries(&mut r, &mut c, &d, temp.path());
    let request =
        viewer_accepts_requests_and_compares(&mut r, &mut c, &d, temp.path(), initial, &id);
    let grant = source_decides(&mut r, &mut c, &d, temp.path(), request);
    viewer_incorporates_scans_deletes_and_locks(&mut r, &mut c, &d, &id, grant);
    demo_and_panic(&mut r, &mut c, &d);
    (r, temp)
}

#[test]
fn diag_full_flow_every_action_is_one_operation() {
    let (recorder, _temp) = recorded_full_flow();
    assert_every_action_was_an_operation(&recorder);
}
#[test]
fn diag_full_flow_records_the_controller_transitions() {
    let (recorder, _temp) = recorded_full_flow();
    assert_controller_transitions(&recorder);
}
#[test]
fn diag_full_flow_logs_no_private_data() {
    let (mut recorder, temp) = recorded_full_flow();
    assert_nothing_private(&mut recorder, temp.path());
}

/// La acción falla con ese código y ese texto, que no sale en el registro. Devuelve los eventos.
fn assert_failure(
    c: &mut Controller,
    d: &Dialog,
    action: Action,
    code: &str,
    text: &str,
) -> Vec<Value> {
    let name = action.name();
    let (view, events) = capture(|| c.dispatch(action, d));
    assert_eq!(view.error.as_deref(), Some(text), "{name}");
    let done = named(&events, "operation.completed");
    assert_eq!(done.len(), 1, "{name}");
    assert_eq!(done[0]["operation"], name);
    assert_eq!(done[0]["outcome"], "error", "{name}");
    assert_eq!(done[0]["error_code"], code, "{name}");
    assert_eq!(done[0]["level"], "WARN", "{name}");
    assert!(!serde_json::to_string(&events).unwrap().contains(text));
    events
}
/// Almacén bloqueado, sin modo y frases que no sirven para crear.
fn locked_and_unlock_failures(c: &mut Controller, d: &Dialog) {
    let events = assert_failure(
        c,
        d,
        Action::List(List { page: 0 }),
        "UI_LOCKED",
        "Desbloquea el almacén",
    );
    let denied = named(&events, "session.guard_denied");
    assert_eq!(denied.len(), 1);
    assert_eq!(denied[0]["reason"], "locked");
    assert_eq!(denied[0]["level"], "DEBUG");
    assert_failure(
        c,
        d,
        Action::Unlock(Unlock {
            phrase: secret("frase sintética de pruebas desktop"),
            confirmation: None,
        }),
        "UI_MODE",
        "Elige un modo",
    );
    run(
        c,
        Action::SelectMode(SelectMode {
            mode: DesktopMode::Viewer,
        }),
        d,
    );
    assert_failure(
        c,
        d,
        Action::Unlock(Unlock {
            phrase: secret("frase sintética de pruebas desktop"),
            confirmation: None,
        }),
        "UI_CONFIRMATION",
        "Repite la frase para crear el almacén",
    );
    assert_failure(
        c,
        d,
        Action::Unlock(Unlock {
            phrase: secret("corta"),
            confirmation: Some(secret("corta")),
        }),
        "VAULT_PHRASE",
        "Revisa la frase y su confirmación (15 caracteres a 512 bytes)",
    );
}
/// Acción del otro modo y acciones sin expediente o sin ejemplo abierto.
fn wrong_mode_and_missing_state(c: &mut Controller, d: &Dialog) {
    unlock(c, DesktopMode::Viewer, d);
    let events = assert_failure(
        c,
        d,
        Action::Import {},
        "UI_MODE",
        "Esta operación pertenece al otro modo",
    );
    assert_eq!(
        named(&events, "session.guard_denied")[0]["reason"],
        "wrong_mode"
    );
    assert_failure(
        c,
        d,
        Action::Compare(Compare { id: "x".into() }),
        "UI_STATE",
        "Abre un expediente",
    );
    assert_failure(
        c,
        d,
        Action::Delete(Delete { confirmed: true }),
        "UI_STATE",
        "Abre un expediente",
    );
    assert_failure(
        c,
        d,
        Action::DemoStep(DemoStep { approve: true }),
        "UI_STATE",
        "Abre el ejemplo ficticio",
    );
}
/// Confirmaciones incompletas, revisión sin importar y un TXT ilegible, que conserva el código tipado de la capa de importación.
fn source_confirmation_and_import_failures(c: &mut Controller, d: &Dialog, temp: &std::path::Path) {
    unlock(c, DesktopMode::Source, d);
    assert_failure(
        c,
        d,
        Action::AcceptRange(AcceptRange {
            boundaries: true,
            participants: false,
            warnings: true,
        }),
        // Sin tramo revisado no hay nada que confirmar; con él, la falta de
        // una confirmación la rechaza el dominio (`IMP_REVIEW`).
        "UI_STATE",
        "Revisa el tramo",
    );
    assert_failure(
        c,
        d,
        Action::ReviewPage(ReviewPage {
            page: usize::MAX,
            query: String::new(),
        }),
        "UI_STATE",
        "Importa una conversación",
    );
    // Un TXT ilegible conserva el código tipado de la capa de importación.
    let broken = temp.join("roto.txt");
    std::fs::write(&broken, [0xff, 0xfe, 0x00]).unwrap();
    d.open.borrow_mut().push_back(broken);
    let (view, events) = capture(|| c.dispatch(Action::Import {}, d));
    let code = named(&events, "operation.completed")[0]["error_code"]
        .as_str()
        .unwrap()
        .to_owned();
    assert!(code.starts_with("IMP_") || code == "APP_INPUT", "{code}");
    assert!(view.error.is_some());
}
// Cada fallo deja su código en la operación y conserva el texto que ve la
// persona, que nunca llega al registro.
#[test]
fn diag_locked_and_unlock_failures_record_their_code() {
    let mut desk = Desk::disk();
    let (c, d, _) = desk.parts();
    locked_and_unlock_failures(c, d);
}
#[test]
fn diag_wrong_mode_and_missing_state_record_their_code() {
    let mut desk = Desk::memory();
    let (c, d, _) = desk.parts();
    wrong_mode_and_missing_state(c, d);
}
#[test]
fn diag_confirmation_and_import_failures_record_their_code() {
    let mut desk = Desk::memory();
    let (c, d, temp) = desk.parts();
    source_confirmation_and_import_failures(c, d, temp);
}

#[test]
fn diag_polling_is_silent_at_info_level() {
    let d = dialogs();
    let mut c = controller();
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
            if !probe::is_open(c) {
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
        c.dispatch(Action::List(List { page: 0 }), &d);
    });
    assert_eq!(lines.lines().count(), 1, "{lines}");
    assert!(lines.contains(r#""operation":"list""#) && lines.contains(r#""level":"INFO""#));
}

#[test]
fn diag_auto_lock_and_redundant_lock_events() {
    let d = dialogs();
    let mut c = controller();
    // Inactividad detectada por el hilo de vigilancia (`view`).
    unlock(&mut c, DesktopMode::Source, &d);
    elapse(Duration::from_secs(301));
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
    clock().turn_back(Duration::from_secs(3600));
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
