//! Registro del emisor: qué eventos deja y qué no contienen.
use super::*;

#[test]
fn log_filler_request_names_the_reason_and_no_position() {
    let mut source = source_v2(3, Some(5));
    let initial = source
        .decide_now(source.preview_initial_now(&[8]).unwrap(), APPROVE)
        .unwrap()
        .unwrap();
    let mut viewer = ViewerCase::open(verify_initial(&initial).unwrap()).unwrap();
    let request = viewer.make_request(13).unwrap();
    let (result, events) = capture(|| source.preview_request_now(&request).map(|_| ()));
    assert_eq!(result, Err(Error::Filler));
    let rejected = named(&events, "request.rejected");
    assert_eq!(rejected.len(), 1);
    assert_eq!(rejected[0]["level"], "WARN");
    assert_eq!(rejected[0]["error_code"], "PROTO_FILLER");
    assert_eq!(rejected[0]["reason"], "filler");
    assert!(rejected[0].get("positions").is_none());
    assert!(events.iter().all(|e| e["level"] != "ERROR"));
}

#[test]
fn log_issuance_and_signing_events() {
    let ((), events) = capture(|| {
        let mut source = source(3);
        let preview = source.preview_initial_now(&[1, 3]).unwrap();
        source.decide_now(preview, APPROVE).unwrap().unwrap();
    });
    let created = named(&events, "issuance.created");
    assert_eq!(created.len(), 1);
    assert_eq!(created[0]["level"], "INFO");
    assert_eq!(created[0]["component"], "source");
    assert_eq!(created[0]["entries"], 3);
    assert!(created[0]["duration_ms"].is_u64());
    let signed = named(&events, "delivery.signed");
    assert_eq!(signed.len(), 2);
    assert_eq!(signed[0]["level"], "DEBUG");
    assert_eq!(signed[0]["purpose"], "self_check");
    assert_eq!(signed[0]["positions"], 3);
    assert_eq!(signed[1]["purpose"], "export");
    assert_eq!(signed[1]["kind"], "initial");
    assert_eq!(signed[1]["positions"], 2, "recuento, no posiciones");
    assert!(signed[1]["bytes"].as_u64().unwrap() > 0 && signed[1]["duration_ms"].is_u64());
    assert!(
        events
            .iter()
            .all(|e| e["level"] != "WARN" && e["level"] != "ERROR")
    );
}

#[test]
fn log_issuance_consent_and_request_rejections() {
    let ((), events) = capture(|| {
        assert!(issue_v1(Vec::new(), "Destino de prueba".into()).is_err());
        let mut source = source(2);
        let stale = source.preview_initial_now(&[1]).unwrap();
        assert!(source.preview_initial_now(&[2, 1]).is_err());
        let initial = source
            .decide_now(source.preview_initial_now(&[2]).unwrap(), APPROVE)
            .unwrap()
            .unwrap();
        assert!(source.decide_now(stale, APPROVE).is_err());
        assert!(source.preview_request_now(&initial).is_err());
        let mut viewer = ViewerCase::open(verify_initial(&initial).unwrap()).unwrap();
        let request = viewer.make_request(1).unwrap();
        let preview = source.preview_request_now(&request).unwrap();
        assert!(source.decide_now(preview, APPROVE).is_err());
        let mut expired = source.preview_request_now(&request).unwrap();
        expired.expires = Instant::now();
        assert!(source.decide_now(expired, APPROVE_ALL).is_err());
        let other = super::source(2);
        assert!(other.preview_request_now(&request).is_err());
    });
    let one = |name: &str| {
        let found = named(&events, name);
        assert_eq!(found.len(), 1, "{name}");
        assert_eq!(found[0]["level"], "WARN", "{name}");
        found[0].clone()
    };
    let event = one("issuance.rejected");
    assert_eq!(event["error_code"], "PROTO_DRAFT");
    assert_eq!(event["reason"], "line_count");
    let event = one("selection.rejected");
    assert_eq!(event["error_code"], "PROTO_DRAFT");
    assert_eq!(event["reason"], "slots");
    let event = one("consent.required");
    assert_eq!(event["error_code"], "PROTO_CONSENT_REQUIRED");
    let stale = named(&events, "consent.stale_preview");
    assert_eq!(stale.len(), 2);
    assert_eq!(stale[0]["error_code"], "PROTO_STALE_PREVIEW");
    assert_eq!(stale[0]["reason"], "revision");
    assert_eq!(stale[1]["reason"], "expired");
    let rejected = named(&events, "request.rejected");
    assert_eq!(rejected.len(), 2);
    assert_eq!(rejected[0]["level"], "WARN");
    assert_eq!(rejected[0]["error_code"], "PROTO_FORMAT");
    assert_eq!(rejected[0]["reason"], "kind");
    assert_eq!(rejected[1]["error_code"], "PROTO_UNKNOWN_RECEIPT");
    assert_eq!(rejected[1]["reason"], "no_initial");
    assert!(events.iter().all(|e| e["level"] != "ERROR"));
}

#[test]
fn log_restore_ok_and_integrity_failures() {
    let mut source = source(3);
    let initial = source
        .decide_now(source.preview_initial_now(&[3]).unwrap(), APPROVE)
        .unwrap()
        .unwrap();
    let mut viewer = ViewerCase::open(verify_initial(&initial).unwrap()).unwrap();
    let request = viewer.make_request(2).unwrap();
    source
        .decide_now(source.preview_request_now(&request).unwrap(), APPROVE)
        .unwrap();
    let stored = source.snapshot().unwrap();
    let (restored, events) = capture(|| SourceCase::restore(&stored));
    assert!(restored.is_ok());
    let event = named(&events, "case.restored")[0];
    assert_eq!(event["level"], "DEBUG");
    assert_eq!(event["revision"], 2);
    assert_eq!(event["entries"], 3);
    assert_eq!(event["positions"], 2);
    assert_eq!(event["count"], 1);
    assert_eq!(event["bytes"], stored.len());
    assert!(
        events
            .iter()
            .all(|e| e["level"] != "WARN" && e["level"] != "ERROR")
    );
    restore_reports_each_integrity_failure(&stored);
}

/// Cada alteración de la instantánea se registra una vez con su paso.
fn restore_reports_each_integrity_failure(stored: &[u8]) {
    let other = super::source(3);
    let foreign = other.delivery(&[3], None).unwrap();
    let snapshot: Value = serde_json::from_slice(stored).unwrap();
    let change = |edit: &dyn Fn(&mut Value)| {
        let mut snapshot = snapshot.clone();
        edit(&mut snapshot);
        serde_json::to_vec(&snapshot).unwrap()
    };
    for (bytes, step, code) in [
        (b"{".to_vec(), "snapshot_json", "PROTO_FORMAT"),
        (
            change(&|s| s["label"] = " ".into()),
            "label",
            "PROTO_PROFILE",
        ),
        (
            change(&|s| s["initial"] = String::from_utf8(foreign.clone()).unwrap().into()),
            "initial_receipt",
            "PROTO_RECEIPT_CONFLICT",
        ),
        (
            change(&|s| s["denied"] = json!([9])),
            "denied",
            "PROTO_PROFILE",
        ),
        (
            change(&|s| s["request_history"] = json!({})),
            "grant_history",
            "PROTO_REQUEST_MISMATCH",
        ),
    ] {
        let (result, events) = capture(|| SourceCase::restore(&bytes).map(|_| ()));
        let failed = named(&events, "case.restore_failed");
        assert_eq!(failed.len(), 1, "{step}");
        assert_eq!(failed[0]["level"], "ERROR");
        assert_eq!(failed[0]["step"], step);
        assert_eq!(failed[0]["error_code"], code);
        assert_eq!(result.unwrap_err().code(), code);
    }
}

#[test]
fn log_256_positions_stay_quiet_at_info() {
    let config = Config {
        level: tracing::level_filters::LevelFilter::INFO,
        format: Format::Json,
        burst: u32::MAX,
        ..Config::default()
    };
    let (positions, lines) = capture_lines(&config, || {
        let source = source(256);
        let bytes = source
            .delivery(&(1..=256).collect::<Vec<_>>(), None)
            .unwrap();
        let mut viewer = ViewerCase::open(verify_initial(&bytes).unwrap()).unwrap();
        assert_eq!(viewer.incorporate(&bytes), Ok(ImportResult::AlreadyApplied));
        verify_initial(&bytes).unwrap().positions().len()
    });
    assert_eq!(positions, 256);
    let lines: Vec<_> = lines.lines().collect();
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(lines[0].contains("issuance.created"));
    // En DEBUG el coste tampoco crece con las posiciones: nada por línea.
    let (_, events) = capture(|| {
        let source = source(256);
        source
            .delivery(&(1..=256).collect::<Vec<_>>(), None)
            .unwrap()
    });
    let detailed = events.iter().filter(|e| e["level"] != "TRACE").count();
    assert!(detailed <= 8, "{detailed}");
    assert!(events.len() <= 40, "{}", events.len());
}
