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
        assert!(event["warnings"].is_u64() && event.get("duration_ms").is_none());
    }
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
        // Un primer campo de tres cifras no es ni día ni año: la línea no es
        // una cabecera, y no una fecha que no existe.
        (b"121/12/26, 9:15 - Iris: Texto", "IMP_HEADER", "header"),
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

/// Centinelas de alias, cuerpo e identificador que el registro no puede citar.
const SENTINELS: [&str; 3] = ["ALIAS_CENTINELA", "CUERPO_CENTINELA", "user987654321"];

/// Lecturas, orden de fecha y rechazos que no pueden citar el contenido.
fn read_new_sources_and_rejections(json: &str) {
    ImportSession::parse_telegram(json.as_bytes()).unwrap();
    let mut session = parse("3/4/26, 9:15 - ALIAS_CENTINELA: CUERPO_CENTINELA");
    assert_eq!(
        session.review_range(1, 1).err(),
        Some(ImportError::DateOrder)
    );
    session.set_date_order(DateOrder::DayMonth).unwrap();
    let mut proven = parse("21/12/26, 9:15 - ALIAS_CENTINELA: CUERPO_CENTINELA");
    assert_eq!(
        proven.set_date_order(DateOrder::MonthDay),
        Err(ImportError::DateOrder)
    );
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
        assert_eq!(
            ImportSession::parse_telegram(bytes.as_bytes()).err(),
            Some(ImportError::Json),
            "{reason}"
        );
    }
    let both_orders = b"13/1/26, 9:15 - ALIAS_CENTINELA: CUERPO_CENTINELA\n1/13/26, 9:15 - ALIAS_CENTINELA: CUERPO_CENTINELA";
    assert_eq!(
        ImportSession::parse(both_orders).err(),
        Some(ImportError::Header)
    );
}

/// Eventos de leer las fuentes nuevas, elegir orden de fecha y varios rechazos.
fn new_sources_events() -> Vec<serde_json::Value> {
    let json = r#"{"name":"ALIAS_CENTINELA","type":"personal_chat","id":1,"messages":[{"id":1,"type":"message","date":"2026-12-21T09:15:00","from":"ALIAS_CENTINELA","from_id":"user987654321","text":"CUERPO_CENTINELA"}]}"#;
    let ((), events) = capture(|| read_new_sources_and_rejections(json));
    events
}

#[test]
fn log_import_parsed_names_the_profile_and_whether_the_date_order_is_pending() {
    let events = new_sources_events();
    let parsed = named(&events, "import.parsed");
    assert_eq!(parsed[0]["profile"], "telegram");
    assert_eq!(parsed[0]["pending"], false);
    assert_eq!(parsed[1]["profile"], "android");
    assert_eq!(parsed[1]["pending"], true);
}

#[test]
fn log_range_before_choosing_the_date_order_is_rejected_with_its_code() {
    let events = new_sources_events();
    let rejected = named(&events, "import.range_rejected");
    assert_eq!(rejected[0]["error_code"], "IMP_DATE_ORDER");
}

#[test]
fn log_date_order_set_is_one_info_event() {
    let events = new_sources_events();
    let set = named(&events, "import.date_order_set");
    assert_eq!(set.len(), 1);
    assert_eq!(set[0]["level"], "INFO");
    // La respuesta es el primer cambio de esa sesión.
    assert_eq!(set[0]["revision"], 1);
}

#[test]
fn log_date_order_against_the_file_is_one_warning() {
    let events = new_sources_events();
    let refused = named(&events, "import.date_order_rejected");
    assert_eq!(refused.len(), 1);
    assert_eq!(refused[0]["level"], "WARN");
    assert_eq!(refused[0]["error_code"], "IMP_DATE_ORDER");
}

#[test]
fn log_json_and_contradictory_date_rejections_name_their_reason() {
    let events = new_sources_events();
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
}

#[test]
fn log_new_sources_and_rejections_carry_no_content() {
    let events = new_sources_events();
    let all = serde_json::to_string(&events).unwrap();
    for sentinel in SENTINELS {
        assert!(!all.contains(sentinel), "{sentinel}");
    }
    assert!(!all.contains("[redacted]"));
}
