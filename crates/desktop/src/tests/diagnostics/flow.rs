//! Recorrido completo: una operación por acción, transiciones y nada privado.
use super::*;

// Centinelas del flujo completo: nada de esto puede salir en el diagnóstico.
const PHRASE: &str = "FRASE_CENTINELA_secreta_0001";

const LABEL: &str = "ETIQUETA_CENTINELA_destinatario";

const QUERY: &str = "CONSULTA_CENTINELA";

const ROOT: &str = "RAIZ_CENTINELA_almacenes";

const CHAT: &str = "CHAT_CENTINELA.txt";

const OTHER_RECEIPT: &str = "RECIBO_CENTINELA_ajeno";

fn unlock_with(recorder: &mut Recorder, desk: &mut Desk, mode: DesktopMode) {
    recorder.ok(desk, Action::SelectMode(SelectMode { mode }));
    recorder.ok(
        desk,
        Action::Unlock(Unlock {
            phrase: secret(PHRASE),
            confirmation: Some(secret(PHRASE)),
        }),
    );
}

/// Sondeo y fallos con el almacén bloqueado.
fn locked_polling_and_refusal(recorder: &mut Recorder, desk: &mut Desk) {
    recorder.ok(desk, Action::Status {});
    assert_eq!(
        recorder.act(desk, Action::Interact {}).error,
        Some(Refusal::UnlockFirst)
    );
}

/// Fuente: importación y revisión hasta congelar el tramo.
fn source_imports_and_reviews(recorder: &mut Recorder, desk: &mut Desk, chat: PathBuf) {
    unlock_with(recorder, desk, DesktopMode::Source);
    recorder.ok(desk, Action::Interact {});
    recorder.ok(desk, Action::List(List { page: 0 }));
    recorder.ok(desk, Action::Import {}); // diálogo cancelado
    desk.offer(chat);
    let view = recorder.ok(desk, Action::Import {});
    assert!(
        serde_json::to_string(&view)
            .unwrap()
            .contains("TEXTO_CENTINELA_PRIMERO")
    );
    recorder.ok(
        desk,
        Action::ReviewPage(ReviewPage {
            page: 0,
            query: QUERY.into(),
        }),
    );
    // El archivo ya demuestra el orden de fecha: no se puede imponer otro.
    assert_eq!(
        recorder
            .act(
                desk,
                Action::SetDateOrder(SetDateOrder { day_first: false })
            )
            .error,
        Some(Refusal::ImportDateOrder)
    );
    recorder.ok(
        desk,
        Action::PrepareRange(PrepareRange { start: 2, end: 4 }),
    );
    recorder.ok(
        desk,
        Action::AcceptRange(AcceptRange {
            boundaries: true,
            participants: true,
            warnings: true,
        }),
    );
    assert_eq!(
        recorder
            .act(desk, Action::MarkBarrier(MarkBarrier { record: 1 }))
            .error,
        Some(Refusal::NoImport)
    );
}

/// Fuente: entrega inicial, tique gastado, reintento cancelado y descarte. Devuelve el recibo y el archivo.
fn source_issues_and_retries(recorder: &mut Recorder, desk: &mut Desk) -> (String, PathBuf) {
    let ticket = preview_id(recorder.ok(
        desk,
        Action::PreviewInitial(PreviewInitial {
            label: LABEL.into(),
            slots: vec![3],
        }),
    ));
    let initial = desk.file("initial.slines");
    desk.save_to(initial.clone());
    let case = case_of(recorder.ok(
        desk,
        Action::Commit(Commit {
            preview_id: ticket.clone(),
            confirm_all: false,
            codes: false,
        }),
    ));
    let id = case.receipt_id.clone();
    assert!(
        recorder
            .act(
                desk,
                Action::Commit(Commit {
                    preview_id: ticket,
                    confirm_all: false,
                    codes: false
                })
            )
            .error
            .is_some()
    );
    let ticket = preview_id(recorder.ok(
        desk,
        Action::Retry(Retry {
            operation: case.operations[0].0.clone(),
        }),
    ));
    recorder.ok(
        desk,
        Action::Commit(Commit {
            preview_id: ticket,
            confirm_all: false,
            codes: false,
        }),
    ); // exportación cancelada
    recorder.ok(desk, Action::OpenCase(OpenCase { id: id.clone() }));
    recorder.ok(desk, Action::ShareAgain {});
    recorder.ok(desk, Action::Discard {});
    (id, initial)
}

/// Lector: entrega inicial, petición y cotejo. Devuelve el archivo de la petición.
fn viewer_accepts_requests_and_compares(
    recorder: &mut Recorder,
    desk: &mut Desk,
    initial: PathBuf,
    id: &str,
) -> PathBuf {
    unlock_with(recorder, desk, DesktopMode::Viewer);
    desk.offer(initial);
    let ticket = preview_id(recorder.ok(desk, Action::ChooseExchange {}));
    let position = previous_of(&recorder.ok(
        desk,
        Action::AcceptDelivery(AcceptDelivery { preview_id: ticket }),
    ));
    let request = desk.file("request.slines");
    desk.save_to(request.clone());
    recorder.ok(
        desk,
        Action::Request(Request {
            position,
            codes: false,
        }),
    );
    recorder.ok(desk, Action::CancelRequest(CancelRequest { position }));
    recorder.ok(
        desk,
        Action::ReactivateRequest(ReactivateRequest { position }),
    );
    assert!(
        recorder
            .act(
                desk,
                Action::Compare(Compare {
                    id: OTHER_RECEIPT.into()
                })
            )
            .error
            .is_some()
    );
    recorder.ok(desk, Action::Compare(Compare { id: id.to_owned() }));
    request
}

/// Fuente: decisión sobre la petición. Devuelve el archivo de la ampliación.
fn source_decides(recorder: &mut Recorder, desk: &mut Desk, request: PathBuf) -> PathBuf {
    unlock_with(recorder, desk, DesktopMode::Source);
    desk.offer(request);
    let ticket = preview_id(recorder.ok(desk, Action::ChooseExchange {}));
    let grant = desk.file("grant.slines");
    desk.save_to(grant.clone());
    recorder.ok(
        desk,
        Action::Decide(Decide {
            preview_id: ticket,
            approve: true,
            confirm_all: false,
            codes: false,
        }),
    );
    grant
}

/// Lector: ampliación, lector de códigos, borrado y bloqueo.
fn viewer_incorporates_scans_deletes_and_locks(
    recorder: &mut Recorder,
    desk: &mut Desk,
    id: &str,
    grant: PathBuf,
) {
    unlock_with(recorder, desk, DesktopMode::Viewer);
    recorder.ok(desk, Action::OpenCase(OpenCase { id: id.to_owned() }));
    desk.offer(grant);
    let ticket = preview_id(recorder.ok(desk, Action::ChooseExchange {}));
    let view = recorder.ok(
        desk,
        Action::AcceptDelivery(AcceptDelivery { preview_id: ticket }),
    );
    assert!(
        serde_json::to_string(&view)
            .unwrap()
            .contains("TEXTO_CENTINELA_SEGUNDO")
    );
    // Lector de códigos: se abre, recibe una imagen sin códigos y se cierra.
    recorder.ok(desk, Action::ScanStart {});
    recorder.ok(desk, blank_frame());
    recorder.ok(desk, Action::ScanCancel {});
    assert_eq!(
        recorder.act(desk, Action::CodesDone {}).error,
        Some(Refusal::NoCodes)
    );
    recorder.ok(desk, Action::Delete(Delete { confirmed: true }));
    recorder.ok(desk, Action::Lock {});
}

/// Ejemplo ficticio y borrado de pánico de todo lo anterior.
fn demo_and_panic(recorder: &mut Recorder, desk: &mut Desk) {
    recorder.ok(desk, Action::Demo {});
    recorder.ok(desk, Action::DemoStep(DemoStep { approve: true }));
    recorder.ok(desk, Action::DemoStep(DemoStep { approve: true }));
    recorder.ok(
        desk,
        Action::DemoCheck(DemoCheck {
            different_receipt: false,
        }),
    );
    recorder.ok(desk, Action::DemoRecipient {});
    recorder.ok(desk, Action::Home {});

    // Borrado de pánico de todo lo anterior.
    recorder.ok(
        desk,
        Action::Panic(Panic {
            scope: WipeScope::All,
            confirmed: true,
        }),
    );
}

/// (a) Todas las acciones han pasado por el contrato de operación, salvo las dos de la frase de coacción, que no dejan constancia a propósito.
fn assert_every_action_was_an_operation(recorder: &Recorder) {
    let expected: BTreeSet<String> = ACTIONS
        .iter()
        .map(|(tag, json)| (serde_json::from_str::<Action>(json).unwrap(), *tag))
        .filter(|(action, _)| !action.is_unlogged())
        .map(|(_, tag)| tag.to_owned())
        .collect();
    assert_eq!(expected.len(), ACTIONS.len() - 2);
    assert_eq!(recorder.operations, expected);
}

/// Transiciones del controlador presentes en el flujo.
fn assert_controller_transitions(recorder: &Recorder) {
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
        "delivery.export_cancelled",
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
        assert!(!named(&recorder.events, name).is_empty(), "falta {name}");
    }
    let results = |name: &str, field: &str| -> Vec<String> {
        named(&recorder.events, name)
            .iter()
            .map(|event| event[field].to_string())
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
    // Una exportación cancelada y tres escritas: de cada una, un evento.
    assert_eq!(
        named(&recorder.events, "delivery.export_cancelled").len(),
        1
    );
    assert_eq!(named(&recorder.events, "delivery.written").len(), 3);
    assert_eq!(
        results("delivery.accepted", "result"),
        ["\"applied\"", "\"applied\""]
    );
    assert_eq!(results("delivery.accepted", "count"), ["1", "1"]);
    assert_eq!(results("case.deleted", "confirmed"), ["true"]);
    assert!(named(&recorder.events, "demo.verifier_accepted_tampered").is_empty());
}

/// (f) Nada privado en ningún evento, propio o de las capas inferiores.
fn assert_nothing_private(flow: &FullFlow) {
    let recorder = &flow.recorder;
    let temp = flow.folder.as_path();
    let all: String = recorder
        .events
        .iter()
        .map(|event| format!("{event}\n"))
        .collect();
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
    let mut ids: BTreeSet<&String> = recorder.ids.iter().collect();
    assert!(ids.len() >= 8, "identificadores recogidos: {}", ids.len());
    // La salida de la entrega inicial se llama siempre "initial": es una
    // palabra fija del formato, no un identificador.
    ids.retain(|id| *id != "initial");
    assert!(ids.iter().all(|id| id.len() >= 16));
    forbidden.extend(ids.into_iter().cloned());
    for secret in &forbidden {
        assert!(!all.contains(secret.as_str()), "fuga en el diagnóstico");
    }
    assert!(!all.contains("[redacted]"), "campo o valor no admitido");
    for event in &recorder.events {
        assert!(event["event_name"].is_string(), "{event}");
        assert!(event["message"].is_string(), "{event}");
    }
}

/// Lo que dejó el recorrido completo: la grabación y la carpeta temporal en
/// la que estuvieron sus archivos y almacenes.
struct FullFlow {
    recorder: Recorder,
    folder: PathBuf,
}

/// Recorre la aplicación entera sobre SQLCipher y disco reales, con cada
/// acción grabada.
fn record_full_flow() -> FullFlow {
    let mut desk = Desk::disk_in(ROOT);
    let mut recorder = Recorder::default();
    let chat = desk.write(
        CHAT,
        "21/12/26, 9:14 - Aviso del sistema\n\
         21/12/26, 9:15 - ALIAS_CENTINELA_UNO: TEXTO_CENTINELA_PRIMERO del martes.\n\
         21/12/26, 9:16 - ALIAS_CENTINELA_UNO: TEXTO_CENTINELA_SEGUNDO del vertido.\n\
         21/12/26, 9:16 - ALIAS_CENTINELA_DOS: TEXTO_CENTINELA_TERCERO de mañana.\n"
            .as_bytes(),
    );
    locked_polling_and_refusal(&mut recorder, &mut desk);
    source_imports_and_reviews(&mut recorder, &mut desk, chat);
    let (id, initial) = source_issues_and_retries(&mut recorder, &mut desk);
    let request = viewer_accepts_requests_and_compares(&mut recorder, &mut desk, initial, &id);
    let grant = source_decides(&mut recorder, &mut desk, request);
    viewer_incorporates_scans_deletes_and_locks(&mut recorder, &mut desk, &id, grant);
    demo_and_panic(&mut recorder, &mut desk);
    FullFlow {
        recorder,
        folder: desk.temp.path().to_owned(),
    }
}

/// El recorrido completo se graba una sola vez; cada prueba comprueba una
/// propiedad distinta de la misma grabación.
fn full_flow() -> &'static FullFlow {
    static FLOW: std::sync::LazyLock<FullFlow> = std::sync::LazyLock::new(record_full_flow);
    &FLOW
}

#[test]
fn diag_full_flow_every_action_is_one_operation() {
    assert_every_action_was_an_operation(&full_flow().recorder);
}

#[test]
fn diag_full_flow_records_the_controller_transitions() {
    assert_controller_transitions(&full_flow().recorder);
}

#[test]
fn diag_full_flow_logs_no_private_data() {
    assert_nothing_private(full_flow());
}
