//! Registro del importador: qué eventos deja y qué no contienen.
use super::*;

#[test]
fn log_import_parsed_carries_only_counts() {
    for (bytes, profile) in [(ANDROID, "android"), (IOS, "ios")] {
        let (session, events) = capture(|| ImportSession::parse(bytes).unwrap());
        assert_eq!(events.len(), 1);
        let event = named(&events, "import.parsed")[0];
        assert_eq!(event["level"], "INFO");
        assert_eq!(event["component"], "transcript");
        assert_eq!(event["profile"], profile);
        assert_eq!(event["entries"], session.records.len());
        assert_eq!(event["bytes"], bytes.len());
        assert!(event["warnings"].is_u64() && event["duration_ms"].is_u64());
    }
}

/// Lecturas, orden de fecha y rechazos que no pueden citar el contenido.
fn read_new_sources_and_rejections(json: &str) {
    ImportSession::parse_telegram(json.as_bytes()).unwrap();
    let mut session = parse("3/4/26, 9:15 - ALIAS_CENTINELA: CUERPO_CENTINELA");
    assert!(session.review_range(1, 1).is_err());
    session.set_date_order(DateOrder::DayMonth).unwrap();
    let mut proven = parse("21/12/26, 9:15 - ALIAS_CENTINELA: CUERPO_CENTINELA");
    assert!(proven.set_date_order(DateOrder::MonthDay).is_err());
    for (bytes, reason) in [
        (json.replace("\"messages\"", "\"chats\""), "account_export"),
        (json.replace("\"messages\"", "\"otros\""), "not_chat"),
        (
            json.replace("\"text\":", "\"text\":[[[[[[[[[[[[]]]]]]]]]]]],\"x\":"),
            "depth",
        ),
        (
            json.chars().take(json.chars().count() - 1).collect(),
            "json",
        ),
    ] {
        assert!(
            ImportSession::parse_telegram(bytes.as_bytes()).is_err(),
            "{reason}"
        );
    }
    assert!(
            ImportSession::parse(
                b"13/1/26, 9:15 - ALIAS_CENTINELA: CUERPO_CENTINELA\n1/13/26, 9:15 - ALIAS_CENTINELA: CUERPO_CENTINELA"
            )
            .is_err()
        );
}

#[test]
fn log_new_sources_date_order_and_json_rejections_carry_no_content() {
    const SENTINELS: [&str; 3] = ["ALIAS_CENTINELA", "CUERPO_CENTINELA", "user987654321"];
    let json = r#"{"name":"ALIAS_CENTINELA","type":"personal_chat","id":1,"messages":[{"id":1,"type":"message","date":"2026-12-21T09:15:00","from":"ALIAS_CENTINELA","from_id":"user987654321","text":"CUERPO_CENTINELA"}]}"#;
    let ((), events) = capture(|| read_new_sources_and_rejections(json));
    let parsed = named(&events, "import.parsed");
    assert_eq!(parsed[0]["profile"], "telegram");
    assert_eq!(parsed[0]["pending"], false);
    assert_eq!(parsed[1]["profile"], "android");
    assert_eq!(parsed[1]["pending"], true);
    let rejected = named(&events, "import.range_rejected");
    assert_eq!(rejected[0]["error_code"], "IMP_DATE_ORDER");
    let set = named(&events, "import.date_order_set");
    assert_eq!(set.len(), 1);
    assert_eq!(set[0]["level"], "INFO");
    let refused = named(&events, "import.date_order_rejected");
    assert_eq!(refused.len(), 1);
    assert_eq!(refused[0]["level"], "WARN");
    assert_eq!(refused[0]["error_code"], "IMP_DATE_ORDER");
    let reasons: Vec<_> = named(&events, "import.rejected")
        .iter()
        .map(|e| (e["error_code"].clone(), e["reason"].clone()))
        .collect();
    assert_eq!(
        serde_json::json!(reasons),
        serde_json::json!([
            ["IMP_JSON", "account_export"],
            ["IMP_JSON", "not_chat"],
            ["IMP_JSON", "depth"],
            ["IMP_JSON", "json"],
            ["IMP_HEADER", "date_order"]
        ])
    );
    let all = serde_json::to_string(&events).unwrap();
    for sentinel in SENTINELS {
        assert!(!all.contains(sentinel), "{sentinel}");
    }
    assert!(!all.contains("[redacted]"));
}

#[test]
fn log_import_rejected_names_the_failing_check() {
    let mut oversized = lines(1).into_bytes();
    oversized.resize(INPUT_LIMIT + 1, b'a');
    let many = lines(50_001);
    for (bytes, code, reason) in [
        (oversized.as_slice(), "IMP_SIZE", "size"),
        (b"\xff".as_slice(), "IMP_ENCODING", "encoding"),
        (b"\0", "IMP_ENCODING", "nul"),
        (b"Texto\r", "IMP_ENCODING", "carriage_return"),
        (
            include_bytes!("../../../../../examples/whatsapp/mezcla.txt").as_slice(),
            "IMP_HEADER",
            "mixed_profiles",
        ),
        (many.as_bytes(), "IMP_COUNT", "count"),
        (b"29/2/25, 9:15 - Iris: Texto", "IMP_HEADER", "date"),
        (
            b"21/12/26, 9:15 - Iris: Texto\n21-12-26 9:15 texto",
            "IMP_HEADER",
            "header",
        ),
        (b"Texto sin cabecera", "IMP_HEADER", "orphan_line"),
        (b"", "IMP_HEADER", "empty"),
    ] {
        let (result, events) = capture(|| ImportSession::parse(bytes).map(|_| ()));
        assert_eq!(result.unwrap_err().code(), code);
        assert_eq!(events.len(), 1, "{reason}");
        let event = named(&events, "import.rejected")[0];
        assert_eq!(event["level"], "WARN");
        assert_eq!(event["error_code"], code);
        assert_eq!(event["reason"], reason);
        assert_eq!(event["bytes"], bytes.len());
    }
}

#[test]
fn log_review_accept_and_barrier_events() {
    let text: String = (0..27)
        .map(|n| format!("21/12/26, 9:15 - Persona {n}: Texto\n"))
        .collect();
    let ((), events) = capture(|| {
        let mut session = parse(&text);
        session.review_range(2, 4).unwrap();
        assert!(session.review_range(0, 0).is_err());
        assert!(session.review_range(1, 27).is_err());
        assert!(session.mark_barrier(0).is_err());
        session.mark_barrier(27).unwrap();
        let stale = session.review_range(1, 2).unwrap();
        session.mark_barrier(26).unwrap();
        assert!(session.accept(&stale, Confirmations::ALL).is_err());
        let mut session = parse(&text);
        let review = session.review_range(1, 2).unwrap();
        assert!(session.accept(&review, WITHOUT_PARTICIPANTS,).is_err());
        let mut session = parse(&text);
        let review = session.review_range(1, 5).unwrap();
        session.accept(&review, Confirmations::ALL).unwrap();
    });
    // Los submódulos del importador siguen emitiendo como `transcript`.
    assert!(events.iter().all(|e| e["component"] == "transcript"));
    let reviewed = named(&events, "import.range_reviewed");
    assert_eq!(reviewed[0]["level"], "DEBUG");
    assert_eq!(reviewed[0]["rows"], 3);
    assert_eq!(reviewed[0]["participants"], 3);
    assert_eq!(reviewed[0]["warnings"], 0);
    let codes: Vec<_> = named(&events, "import.range_rejected")
        .iter()
        .map(|e| (e["level"].clone(), e["error_code"].clone()))
        .collect();
    assert_eq!(
        serde_json::json!(codes),
        serde_json::json!([["WARN", "IMP_RANGE"], ["WARN", "IMP_PARTICIPANTS"]])
    );
    assert_eq!(
        named(&events, "import.barrier_rejected")[0]["error_code"],
        "IMP_RANGE"
    );
    assert_eq!(named(&events, "import.barrier_marked").len(), 2);
    let reasons: Vec<_> = named(&events, "import.accept_rejected")
        .iter()
        .map(|e| {
            assert_eq!(e["level"], "WARN");
            assert_eq!(e["error_code"], "IMP_REVIEW");
            e["reason"].clone()
        })
        .collect();
    assert_eq!(reasons, ["stale_review", "missing_confirmation"]);
    let accepted = named(&events, "import.accepted");
    assert_eq!(accepted.len(), 1);
    assert_eq!(accepted[0]["level"], "INFO");
    assert_eq!(accepted[0]["rows"], 5);
}

/// Segmentos base64url de todo lo firmado dentro de un archivo de intercambio.
fn segments(file: &[u8], into: &mut Vec<String>) {
    let envelope: serde_json::Value = serde_json::from_slice(file).unwrap();
    for field in ["receiptId", "requestId"] {
        if let Some(id) = envelope.get(field).and_then(|v| v.as_str()) {
            into.push(id.into());
        }
    }
    if let Some(key) = envelope.get("key") {
        into.push(key["x"].as_str().unwrap().into());
        into.push(key["y"].as_str().unwrap().into());
    }
    let Some(delivery) = envelope.get("delivery").and_then(|v| v.as_str()) else {
        return;
    };
    into.extend(delivery.split('.').map(str::to_owned));
    let (_, payload) = crate::test_support::read_compact(delivery).unwrap();
    let payload: serde_json::Value = serde_json::from_slice(&payload).unwrap();
    into.push(payload["receiptId"].as_str().unwrap().into());
    if let Some(id) = payload.get("requestId").and_then(|v| v.as_str()) {
        into.push(id.into());
    }
    into.extend(
        payload["presentation"]
            .as_str()
            .unwrap()
            .split(['~', '.'])
            .filter(|part| !part.is_empty())
            .map(str::to_owned),
    );
}

/// Recorrido completo con rechazos. Devuelve lo que no puede aparecer en el registro.
fn full_flow_with_rejections(text: &str) -> Vec<String> {
    let mut secrets = Vec::new();
    // Rechazos con el mismo contenido: tampoco pueden citarlo.
    assert!(
        ImportSession::parse(format!("{text}21-12-26 9:15 CUERPO_CENTINELA_UNO").as_bytes())
            .is_err()
    );
    let mut session = parse(text);
    assert!(session.review_range(1, 9).is_err());
    let review = session.review_range(1, 3).unwrap();
    let mut source = issue_v1(
        session.accept(&review, Confirmations::ALL).unwrap(),
        "DESTINO_CENTINELA".into(),
    )
    .unwrap();
    secrets.push(source.receipt_id().to_owned());
    let initial = source
        .decide_now(source.preview_initial_now(&[3]).unwrap(), APPROVE)
        .unwrap()
        .unwrap();
    let mut viewer = ViewerCase::open(verify_initial(&initial).unwrap()).unwrap();
    secrets.push(viewer.receipt_id().to_owned());
    assert!(viewer.compare_receipt("REFERENCIA_CENTINELA").is_err());
    secrets.push("REFERENCIA_CENTINELA".into());
    viewer.compare_receipt(source.receipt_id()).unwrap();
    let request = viewer.make_request(2).unwrap();
    viewer.make_request(2).unwrap();
    let denied = viewer.make_request(1).unwrap();
    assert!(
        source
            .decide_now(source.preview_request_now(&denied).unwrap(), Decision::Deny)
            .unwrap()
            .is_none()
    );
    let grant = source
        .decide_now(source.preview_request_now(&request).unwrap(), APPROVE)
        .unwrap()
        .unwrap();
    assert!(source.preview_request_now(&request).is_err());
    // Una entrega manipulada pasa por los rechazos de verificación.
    let mut tampered = grant.clone();
    let at = tampered.len() - 12;
    tampered[at] = if tampered[at] == b'A' { b'B' } else { b'A' };
    assert!(viewer.incorporate(&tampered).is_err());
    viewer.incorporate(&grant).unwrap();
    viewer.incorporate(&grant).unwrap();
    assert!(viewer.incorporate(&request).is_err());
    // Guardar y restaurar repite toda la verificación.
    let stored = source.snapshot().unwrap();
    SourceCase::restore(&stored).unwrap();
    ViewerCase::restore(&viewer.snapshot().unwrap()).unwrap();
    let mut damaged = stored.to_vec();
    let at = damaged.len() / 2;
    damaged[at] ^= 1;
    let _ = SourceCase::restore(&damaged);
    for file in [&initial, &request, &denied, &grant] {
        segments(file, &mut secrets);
    }
    secrets
}

/// El mismo recorrido sin rechazos, hasta incorporar la ampliación.
fn accepted_flow(text: &str) {
    let mut session = parse(text);
    let review = session.review_range(1, 3).unwrap();
    let mut source = issue_v1(
        session.accept(&review, Confirmations::ALL).unwrap(),
        "DESTINO_CENTINELA".into(),
    )
    .unwrap();
    let initial = source
        .decide_now(source.preview_initial_now(&[3]).unwrap(), APPROVE)
        .unwrap()
        .unwrap();
    let mut viewer = ViewerCase::open(verify_initial(&initial).unwrap()).unwrap();
    let request = viewer.make_request(2).unwrap();
    let grant = source
        .decide_now(source.preview_request_now(&request).unwrap(), APPROVE)
        .unwrap()
        .unwrap();
    viewer.incorporate(&grant).unwrap();
}

/// Ni centinelas ni material firmado en el registro, y todos los eventos esperados.
fn assert_full_flow_leaks_nothing(
    events: &[serde_json::Value],
    secrets: &[String],
    sentinels: &[&str],
) {
    let all = serde_json::to_string(&events).unwrap();
    for sentinel in sentinels {
        assert!(!all.contains(sentinel), "{sentinel}");
    }
    assert!(secrets.len() > 20);
    for secret in secrets {
        assert!(secret.len() >= 16, "segmento demasiado corto para buscarlo");
        assert!(
            !all.contains(secret.as_str()),
            "material firmado o identificador en el registro"
        );
    }
    assert!(!all.contains("[redacted]"));
    assert!(!all.contains("urn:uuid"));
    for event in events {
        assert!(event["event_name"].is_string(), "{event}");
        assert!(event["message"].is_string(), "{event}");
    }
    for name in [
        "import.parsed",
        "import.rejected",
        "import.accepted",
        "issuance.created",
        "delivery.signed",
        "signature.verified",
        "signature.rejected",
        "request.prepared",
        "request.rejected",
        "delivery.rejected",
        "case.restored",
        "case.snapshot",
        "document.read",
    ] {
        assert!(!named(events, name).is_empty(), "{name}");
    }
}

#[test]
fn log_full_flow_leaks_no_content_identifiers_or_signed_material() {
    const SENTINELS: [&str; 6] = [
        "ETIQUETA_CENTINELA",
        "OTRA_CENTINELA",
        "CUERPO_CENTINELA_UNO",
        "CUERPO_CENTINELA_DOS",
        "CUERPO_CENTINELA_TRES",
        "DESTINO_CENTINELA",
    ];
    let text = "21/12/26, 9:15 - ETIQUETA_CENTINELA: CUERPO_CENTINELA_UNO\n21/12/26, 9:16 - ETIQUETA_CENTINELA: CUERPO_CENTINELA_DOS\ncontinúa CUERPO_CENTINELA_DOS\n21/12/26, 9:17 - OTRA_CENTINELA: CUERPO_CENTINELA_TRES\n";
    let (secrets, events) = capture(|| full_flow_with_rejections(text));
    assert_full_flow_leaks_nothing(&events, &secrets, &SENTINELS);
    // Con el nivel INFO el mismo recorrido deja solo las transiciones.
    let config = Config {
        level: tracing::level_filters::LevelFilter::INFO,
        format: Format::Json,
        burst: u32::MAX,
        ..Config::default()
    };
    let ((), lines) = capture_lines(&config, || accepted_flow(text));
    let names: Vec<_> = lines
        .lines()
        .map(|l| serde_json::from_str::<serde_json::Value>(l).unwrap()["event_name"].clone())
        .collect();
    assert_eq!(
        names,
        ["import.parsed", "import.accepted", "issuance.created"]
    );
}
