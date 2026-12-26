//! Registro del emisor: qué eventos deja y qué no contienen.
use super::*;
use crate::test_support::TestEntropy;

#[test]
fn log_filler_request_names_the_reason_and_no_position() {
    let mut source = source_v2(3, 5);
    let initial = source
        .decide_now(source.preview_initial_now(&[8]).unwrap(), APPROVE)
        .unwrap()
        .unwrap();
    let mut viewer = ViewerCase::open(verify_initial(&initial).unwrap());
    let request = viewer.make_request(13, &mut TestEntropy).unwrap();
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

/// Eventos de emitir un tramo de tres y entregar dos posiciones.
fn issuance_events() -> Vec<Value> {
    let ((), events) = capture(|| {
        let mut source = source(3);
        let preview = source.preview_initial_now(&[1, 3]).unwrap();
        source.decide_now(preview, APPROVE).unwrap().unwrap();
    });
    events
}

#[test]
fn log_issuance_is_one_info_event_with_the_entry_count() {
    let events = issuance_events();
    let created = named(&events, "issuance.created");
    assert_eq!(created.len(), 1);
    assert_eq!(created[0]["level"], "INFO");
    assert_eq!(created[0]["component"], "source");
    assert_eq!(created[0]["entries"], 3);
    // El dominio no lee el reloj: la duración consta en la operación.
    assert!(created[0].get("duration_ms").is_none());
}

#[test]
fn log_signing_says_its_purpose_and_counts_positions_without_naming_them() {
    let events = issuance_events();
    let signed = named(&events, "delivery.signed");
    assert_eq!(signed.len(), 2);
    assert_eq!(signed[0]["level"], "DEBUG");
    assert_eq!(signed[0]["purpose"], "self_check");
    assert_eq!(signed[0]["positions"], 3);
    assert_eq!(signed[1]["purpose"], "export");
    assert_eq!(signed[1]["kind"], "initial");
    assert_eq!(signed[1]["positions"], 2, "recuento, no posiciones");
    assert!(signed[1]["bytes"].as_u64().unwrap() > 0);
}

#[test]
fn log_issuance_and_delivery_leave_no_warning_or_error() {
    let events = issuance_events();
    assert!(
        events
            .iter()
            .all(|e| e["level"] != "WARN" && e["level"] != "ERROR")
    );
}

/// Eventos de un rechazo de cada clase: emisión, selección, consentimiento,
/// vista caducada y petición.
fn rejection_events() -> Vec<Value> {
    let ((), events) = capture(|| {
        let empty = issue_v1(Vec::new(), "Destino de prueba".into());
        assert_eq!(empty.err(), Some(Error::Draft));
        let mut source = source(2);
        let stale = source.preview_initial_now(&[1]).unwrap();
        assert_eq!(
            source.preview_initial_now(&[2, 1]).err(),
            Some(Error::Draft)
        );
        let initial = source
            .decide_now(source.preview_initial_now(&[2]).unwrap(), APPROVE)
            .unwrap()
            .unwrap();
        assert_eq!(source.decide_now(stale, APPROVE), Err(Error::StalePreview));
        assert_eq!(
            source.preview_request_now(&initial).err(),
            Some(Error::Format)
        );
        let mut viewer = ViewerCase::open(verify_initial(&initial).unwrap());
        let request = viewer.make_request(1, &mut TestEntropy).unwrap();
        let preview = source.preview_request_now(&request).unwrap();
        assert_eq!(
            source.decide_now(preview, APPROVE),
            Err(Error::ConsentRequired)
        );
        let shown = Instant::now();
        let expired = source.preview_request(&request, shown).unwrap();
        let too_late = shown + crate::PREVIEW_LIFETIME;
        assert_eq!(
            source.approve(expired, true, too_late),
            Err(Error::StalePreview)
        );
        let other = super::source(2);
        // Ese expediente aún no ha entregado nada: no hay a qué responder.
        assert_eq!(
            other.preview_request_now(&request).err(),
            Some(Error::UnknownReceipt)
        );
    });
    events
}

/// El único aviso con ese nombre.
fn one(events: &[Value], name: &str) -> Value {
    let found = named(events, name);
    assert_eq!(found.len(), 1, "{name}");
    assert_eq!(found[0]["level"], "WARN", "{name}");
    found[0].clone()
}

#[test]
fn log_rejected_issuance_is_one_warning_naming_the_line_count() {
    let event = one(&rejection_events(), "issuance.rejected");
    assert_eq!(event["error_code"], "PROTO_DRAFT");
    assert_eq!(event["reason"], "line_count");
}

#[test]
fn log_rejected_selection_is_one_warning_naming_the_slots() {
    let event = one(&rejection_events(), "selection.rejected");
    assert_eq!(event["error_code"], "PROTO_DRAFT");
    assert_eq!(event["reason"], "slots");
}

#[test]
fn log_missing_consent_is_one_warning_with_its_code() {
    let event = one(&rejection_events(), "consent.required");
    assert_eq!(event["error_code"], "PROTO_CONSENT_REQUIRED");
}

#[test]
fn log_stale_preview_says_whether_it_was_revised_or_expired() {
    let events = rejection_events();
    let stale = named(&events, "consent.stale_preview");
    assert_eq!(stale.len(), 2);
    assert_eq!(stale[0]["error_code"], "PROTO_STALE_PREVIEW");
    assert_eq!(stale[0]["reason"], "revision");
    assert_eq!(stale[1]["reason"], "expired");
}

#[test]
fn log_rejected_request_names_the_kind_or_the_missing_initial_delivery() {
    let events = rejection_events();
    let rejected = named(&events, "request.rejected");
    assert_eq!(rejected.len(), 2);
    assert_eq!(rejected[0]["level"], "WARN");
    assert_eq!(rejected[0]["error_code"], "PROTO_FORMAT");
    assert_eq!(rejected[0]["reason"], "kind");
    assert_eq!(rejected[1]["error_code"], "PROTO_UNKNOWN_RECEIPT");
    assert_eq!(rejected[1]["reason"], "no_initial");
}

#[test]
fn log_rejections_of_what_the_person_did_are_never_errors() {
    let events = rejection_events();
    assert!(events.iter().all(|e| e["level"] != "ERROR"));
}

#[test]
fn log_256_positions_leave_one_line_at_info() {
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
        let mut viewer = ViewerCase::open(verify_initial(&bytes).unwrap());
        assert_eq!(viewer.incorporate(&bytes), Ok(ImportResult::AlreadyApplied));
        verify_initial(&bytes).unwrap().positions().len()
    });
    assert_eq!(positions, 256);
    let lines: Vec<_> = lines.lines().collect();
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(lines[0].contains("issuance.created"));
}

#[test]
fn log_256_positions_do_not_grow_the_detail_per_position() {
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
