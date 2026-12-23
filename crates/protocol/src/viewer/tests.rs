use super::*;
use crate::test_support::{Document, read_compact, read_document};
const INITIAL: &[u8] = include_bytes!("../../../../examples/interop/01-inicial.slines");
const GRANT: &[u8] = include_bytes!("../../../../examples/interop/03-ampliacion.slines");
const OTHER: &[u8] = include_bytes!("../../../../examples/interop/05-otro-recibo.slines");
const REQUEST: &[u8] = include_bytes!("../../../../examples/interop/02-pedir-contexto.slines");
fn case() -> ViewerCase {
    ViewerCase::open(verify_initial(INITIAL).unwrap()).unwrap()
}
#[test]
#[ignore = "requiere vectores sintéticos generados por otras plataformas o implementaciones"]
fn interop_cross_platform() {
    let root = std::path::PathBuf::from(
        std::env::var_os("SEALEDLINES_INTEROP_DIR")
            .expect("Define SEALEDLINES_INTEROP_DIR con los vectores sintéticos"),
    );
    let cases = if root.join("initial.slines").is_file() {
        vec![root]
    } else {
        let cases: Vec<_> = std::fs::read_dir(root)
            .unwrap()
            .map(|e| e.unwrap().path())
            .filter(|p| p.join("initial.slines").is_file())
            .collect();
        assert_eq!(cases.len(), 6, "Se requieren los seis emisores nativos");
        cases
    };
    for directory in cases {
        let initial = std::fs::read(directory.join("initial.slines")).unwrap();
        let request = std::fs::read(directory.join("request.slines")).unwrap();
        let grant = std::fs::read(directory.join("grant.slines")).unwrap();
        let mut case = ViewerCase::open(verify_initial(&initial).unwrap()).unwrap();
        let request = read_document(Document::Envelope, &request).unwrap();
        assert_eq!(request["receiptId"], case.receipt_id);
        assert_eq!(request["slot"], 2);
        case.pending
            .insert(request["requestId"].as_str().unwrap().into(), 2);
        assert_eq!(case.incorporate(&grant), Ok(ImportResult::Applied));
        assert!(matches!(
            case.visible_lines()[0],
            VisibleLine::Private { position: 1 }
        ));
        assert!(matches!(
            case.visible_lines()[1],
            VisibleLine::Revealed { position: 2, .. }
        ));
        assert_eq!(case.incorporate(&grant), Ok(ImportResult::AlreadyApplied));
    }
}
#[test]
fn v02_v05_v10_two_deliveries_exact_slots_and_duplicates() {
    let verified = verify_initial(INITIAL).unwrap();
    assert_eq!(verified.positions(), vec![3]);
    let mut case = ViewerCase::open(verified).unwrap();
    assert_eq!(case.comparison(), Comparison::Pending);
    assert!(matches!(
        case.visible_lines()[0],
        VisibleLine::Private { position: 1 }
    ));
    assert!(matches!(
        case.visible_lines()[1],
        VisibleLine::Private { position: 2 }
    ));
    assert!(
        matches!(&case.visible_lines()[2], VisibleLine::Revealed { alias, text, .. } if alias == "B" && text == "Si haces eso, no vuelvas mañana.")
    );
    let request = read_document(Document::Envelope, REQUEST).unwrap();
    case.pending
        .insert(request["requestId"].as_str().unwrap().into(), 2);
    assert_eq!(case.incorporate(GRANT), Ok(ImportResult::Applied));
    assert!(
        matches!(&case.visible_lines()[1], VisibleLine::Revealed { position: 2, alias, text } if alias == "A" && text == "Voy a denunciar el vertido.")
    );
    assert!(matches!(
        case.visible_lines()[0],
        VisibleLine::Private { .. }
    ));
    assert_eq!(case.incorporate(GRANT), Ok(ImportResult::AlreadyApplied));
    assert_eq!(case.incorporate(INITIAL), Ok(ImportResult::AlreadyApplied));
}
#[test]
fn v04_v06_v07_context_and_comparison_preserve_state() {
    assert!(matches!(verify_initial(GRANT), Err(Error::UnknownReceipt)));
    let mut case = case();
    let before = case.visible_lines();
    assert_eq!(case.incorporate(GRANT), Err(Error::RequestMismatch));
    assert!(case.visible_lines() == before);
    assert_eq!(case.incorporate(OTHER), Err(Error::ReceiptConflict));
    assert!(case.visible_lines() == before);
    assert_eq!(
        case.compare_receipt("otra referencia"),
        Err(Error::CompareMismatch)
    );
    assert_eq!(case.incorporate(GRANT), Err(Error::CompareMismatch));
    case.compare_receipt(&case.receipt_id.clone()).unwrap();
    assert_eq!(case.comparison(), Comparison::Matched);
    let independent = ViewerCase::open(verify_initial(OTHER).unwrap()).unwrap();
    assert_ne!(independent.receipt_id(), case.receipt_id());
}
#[test]
fn v08_modified_delivery_never_changes_previous_state() {
    use base64::{Engine, prelude::BASE64_URL_SAFE_NO_PAD};
    let mut case = case();
    let before = case.visible_lines();
    let mut envelope: Value = serde_json::from_slice(INITIAL).unwrap();
    let (_, payload) = read_compact(envelope["delivery"].as_str().unwrap()).unwrap();
    let mut payload: Value = serde_json::from_slice(&payload).unwrap();
    payload["slots"] = serde_json::json!([2]);
    let parts: Vec<_> = envelope["delivery"].as_str().unwrap().split('.').collect();
    envelope["delivery"] = format!(
        "{}.{}.{}",
        parts[0],
        BASE64_URL_SAFE_NO_PAD.encode(serde_json::to_vec(&payload).unwrap()),
        parts[2]
    )
    .into();
    assert_eq!(
        case.incorporate(&serde_json::to_vec(&envelope).unwrap()),
        Err(Error::Signature)
    );
    assert!(case.visible_lines() == before);
}

const INITIAL_V2: &[u8] = include_bytes!("../../../../examples/interop-v2/01-inicial.slines");
const REQUEST_V2: &[u8] =
    include_bytes!("../../../../examples/interop-v2/02-pedir-contexto.slines");
const GRANT_V2: &[u8] = include_bytes!("../../../../examples/interop-v2/03-ampliacion.slines");
const FILLER_V2: &[u8] = include_bytes!("../../../../examples/interop-v2/04-pedir-relleno.slines");
fn position(value: &Value) -> u16 {
    u16::try_from(value.as_u64().unwrap()).unwrap()
}
fn positions(value: &Value) -> Vec<u16> {
    value.as_array().unwrap().iter().map(position).collect()
}
fn revealed(case: &ViewerCase) -> Vec<u16> {
    case.visible_lines()
        .iter()
        .filter_map(|line| match line {
            VisibleLine::Revealed { position, .. } => Some(*position),
            VisibleLine::Private { .. } => None,
        })
        .collect()
}
#[test]
fn v2_fixed_vectors_two_deliveries_padding_and_no_mixing() {
    let expected: Value = serde_json::from_slice(include_bytes!(
        "../../../../examples/interop-v2/esperado.json"
    ))
    .unwrap();
    let verified = verify_initial(INITIAL_V2).unwrap();
    assert_eq!(verified.format_version(), 2);
    assert_eq!(verified.receipt_id(), expected["receiptId"]);
    assert_eq!(verified.positions(), positions(&expected["firstVisible"]));
    let mut case = ViewerCase::open(verified).unwrap();
    assert_eq!(case.format_version(), 2);
    // El visor ve el cubo entero: no sabe cuántas posiciones son mensajes.
    assert_eq!(case.visible_lines().len(), 16);
    assert_eq!(revealed(&case), positions(&expected["firstVisible"]));
    assert!(
        matches!(&case.visible_lines()[4], VisibleLine::Revealed { alias, text, .. } if alias == "B" && text == "Si haces eso, no vuelvas mañana.")
    );
    // Sin petición pendiente la ampliación no entra; con ella, una sola vez.
    assert_eq!(case.incorporate(GRANT_V2), Err(Error::RequestMismatch));
    let request = read_document(Document::Envelope, REQUEST_V2).unwrap();
    let slot = position(&request["slot"]);
    case.pending
        .insert(request["requestId"].as_str().unwrap().into(), slot);
    assert_eq!(case.incorporate(GRANT_V2), Ok(ImportResult::Applied));
    assert_eq!(revealed(&case), positions(&expected["afterGrantVisible"]));
    assert!(
        matches!(&case.visible_lines()[3], VisibleLine::Revealed { alias, text, .. } if alias == "A" && text == "Voy a denunciar el vertido.")
    );
    assert_eq!(case.incorporate(GRANT_V2), Ok(ImportResult::AlreadyApplied));
    assert_eq!(
        case.incorporate(INITIAL_V2),
        Ok(ImportResult::AlreadyApplied)
    );
    // Una posición de relleno se puede pedir como cualquier hueco.
    let filler = read_document(Document::Envelope, FILLER_V2).unwrap();
    let filler = position(&filler["slot"]);
    assert_eq!(u64::from(filler), expected["fillerRequested"]);
    assert!(case.make_request(filler).is_ok());
    assert_formats_do_not_mix(&mut case);
}
/// Los expedientes v1 y v2 no se mezclan en ningún sentido: una ampliación
/// ajena no supera la firma y otra inicial es otro recibo.
fn assert_formats_do_not_mix(case: &mut ViewerCase) {
    let before = case.visible_lines();
    assert_eq!(case.incorporate(GRANT), Err(Error::Signature));
    assert_eq!(case.incorporate(INITIAL), Err(Error::ReceiptConflict));
    assert!(case.visible_lines() == before);
    let mut first = self::case();
    assert_eq!(first.incorporate(GRANT_V2), Err(Error::Signature));
    assert_eq!(first.incorporate(INITIAL_V2), Err(Error::ReceiptConflict));
    assert!(matches!(
        verify_initial(GRANT_V2),
        Err(Error::UnknownReceipt)
    ));
}
#[test]
#[ignore = "requiere vectores v2 sintéticos generados por otra implementación"]
fn interop_v2_cross_platform() {
    let directory = std::path::PathBuf::from(
        std::env::var_os("SEALEDLINES_INTEROP_DIR")
            .expect("Define SEALEDLINES_INTEROP_DIR con los vectores sintéticos"),
    );
    let initial = std::fs::read(directory.join("initial.slines")).unwrap();
    let request = std::fs::read(directory.join("request.slines")).unwrap();
    let grant = std::fs::read(directory.join("grant.slines")).unwrap();
    let mut case = ViewerCase::open(verify_initial(&initial).unwrap()).unwrap();
    assert_eq!(case.format_version(), 2);
    assert_eq!(case.visible_lines().len(), 16);
    let before = revealed(&case);
    assert_eq!(before.len(), 1);
    let request = read_document(Document::Envelope, &request).unwrap();
    assert_eq!(request["receiptId"], case.receipt_id);
    let slot = position(&request["slot"]);
    assert_eq!(slot + 1, before[0]);
    case.pending
        .insert(request["requestId"].as_str().unwrap().into(), slot);
    assert_eq!(case.incorporate(&grant), Ok(ImportResult::Applied));
    assert_eq!(revealed(&case), [slot, slot + 1]);
    assert_eq!(case.incorporate(&grant), Ok(ImportResult::AlreadyApplied));
}

use sealedlines_diagnostics::testing::{capture, named};

fn tampered() -> Vec<u8> {
    use base64::{Engine, prelude::BASE64_URL_SAFE_NO_PAD};
    let mut envelope: Value = serde_json::from_slice(INITIAL).unwrap();
    let (_, payload) = read_compact(envelope["delivery"].as_str().unwrap()).unwrap();
    let mut payload: Value = serde_json::from_slice(&payload).unwrap();
    payload["slots"] = serde_json::json!([2]);
    let parts: Vec<_> = envelope["delivery"].as_str().unwrap().split('.').collect();
    envelope["delivery"] = format!(
        "{}.{}.{}",
        parts[0],
        BASE64_URL_SAFE_NO_PAD.encode(serde_json::to_vec(&payload).unwrap()),
        parts[2]
    )
    .into();
    serde_json::to_vec(&envelope).unwrap()
}
#[test]
fn log_verification_success() {
    let (verified, events) = capture(|| verify_initial(INITIAL));
    assert!(verified.is_ok());
    let found = named(&events, "signature.verified");
    assert_eq!(found.len(), 1);
    let event = found[0];
    assert_eq!(event["level"], "DEBUG");
    assert_eq!(event["component"], "viewer");
    assert_eq!(event["kind"], "initial");
    assert_eq!(event["entries"], 3);
    assert_eq!(event["positions"], 1);
    assert!(event["bytes"].as_u64().unwrap() > 0 && event["duration_ms"].is_u64());
    assert!(
        events
            .iter()
            .all(|e| e["level"] != "WARN" && e["level"] != "ERROR")
    );
}
#[test]
fn log_verification_failure_names_the_failed_check() {
    let bytes = tampered();
    let (result, events) = capture(|| verify_initial(&bytes).map(|_| ()));
    assert_eq!(result, Err(Error::Signature));
    let found = named(&events, "signature.rejected");
    assert_eq!(found.len(), 1);
    let event = found[0];
    assert_eq!(event["level"], "WARN");
    assert_eq!(event["error_code"], "PROTO_SIGNATURE");
    assert_eq!(event["step"], "outer_jws");
    assert_eq!(event["reason"], "signature");
    assert_eq!(event["error_type"], "invalid_signature");
    assert!(events.iter().all(|e| e["level"] != "ERROR"));
    assert!(named(&events, "signature.verified").is_empty());

    // Cada comprobación deja su propio paso, no un error genérico.
    let mut envelope: Value = serde_json::from_slice(INITIAL).unwrap();
    let other: Value = serde_json::from_slice(OTHER).unwrap();
    envelope["key"] = other["key"].clone();
    let wrong_key = serde_json::to_vec(&envelope).unwrap();
    for (bytes, step, code) in [
        (b"{}".as_slice(), "envelope", "PROTO_FORMAT"),
        (GRANT, "kind", "PROTO_UNKNOWN_RECEIPT"),
        (REQUEST, "kind", "PROTO_FORMAT"),
        (wrong_key.as_slice(), "outer_jws", "PROTO_SIGNATURE"),
    ] {
        let (result, events) = capture(|| verify_initial(bytes).map(|_| ()));
        let found = named(&events, "signature.rejected");
        assert_eq!(found.len(), 1, "{step}");
        assert_eq!(found[0]["level"], "WARN");
        assert_eq!(found[0]["step"], step);
        assert_eq!(found[0]["error_code"], code);
        assert_eq!(result.unwrap_err().code(), code);
    }
}
#[test]
fn log_incorporate_applied_already_applied_and_conflicts() {
    let mut case = case();
    assert_rejections_are_logged_once(&mut case);
    let request = read_document(Document::Envelope, REQUEST).unwrap();
    case.pending
        .insert(request["requestId"].as_str().unwrap().into(), 2);
    assert_incorporation_is_logged(&mut case);
    case.compare_receipt("otra referencia").unwrap_err();
    assert_blocked_case_logs_the_reason(&request);
}
fn assert_rejections_are_logged_once(case: &mut ViewerCase) {
    let (result, events) = capture(|| case.incorporate(GRANT));
    assert_eq!(result, Err(Error::RequestMismatch));
    let event = named(&events, "delivery.rejected")[0];
    assert_eq!(event["level"], "WARN");
    assert_eq!(event["error_code"], "PROTO_REQUEST_MISMATCH");
    assert_eq!(event["reason"], "request");
    assert!(named(&events, "delivery.incorporated").is_empty());

    let (result, events) = capture(|| case.incorporate(OTHER));
    assert_eq!(result, Err(Error::ReceiptConflict));
    let found = named(&events, "delivery.rejected");
    assert_eq!(found.len(), 1);
    assert_eq!(found[0]["level"], "WARN");
    assert_eq!(found[0]["error_code"], "PROTO_RECEIPT_CONFLICT");
    assert_eq!(found[0]["reason"], "receipt");

    let bytes = tampered();
    let (result, events) = capture(|| case.incorporate(&bytes));
    assert_eq!(result, Err(Error::Signature));
    assert_eq!(named(&events, "signature.rejected").len(), 1);
    assert!(
        named(&events, "delivery.rejected").is_empty(),
        "un rechazo se registra una sola vez"
    );
}
fn assert_incorporation_is_logged(case: &mut ViewerCase) {
    let (result, events) = capture(|| case.incorporate(GRANT));
    assert_eq!(result, Ok(ImportResult::Applied));
    let found = named(&events, "delivery.incorporated");
    assert_eq!(found.len(), 1);
    assert_eq!(found[0]["level"], "INFO");
    assert_eq!(found[0]["result"], "applied");
    assert_eq!(found[0]["bytes"], GRANT.len());
    assert_eq!(found[0]["revision"], 1);

    let (result, events) = capture(|| case.incorporate(GRANT));
    assert_eq!(result, Ok(ImportResult::AlreadyApplied));
    let found = named(&events, "delivery.incorporated");
    assert_eq!(found.len(), 1);
    assert_eq!(found[0]["level"], "DEBUG");
    assert_eq!(found[0]["result"], "already_applied");
}
fn assert_blocked_case_logs_the_reason(request: &Value) {
    let mut blocked = case();
    blocked.compare_receipt("otra referencia").unwrap_err();
    blocked
        .pending
        .insert(request["requestId"].as_str().unwrap().into(), 2);
    let (result, events) = capture(|| blocked.incorporate(GRANT));
    assert_eq!(result, Err(Error::CompareMismatch));
    let event = named(&events, "delivery.rejected")[0];
    assert_eq!(event["error_code"], "PROTO_COMPARE_MISMATCH");
    assert_eq!(event["reason"], "blocked");
    assert!(events.iter().all(|e| e["level"] != "ERROR"));
}
#[test]
fn log_request_reuse_and_restore() {
    let mut case = case();
    let (first, events) = capture(|| case.make_request(2).unwrap());
    let event = named(&events, "request.prepared")[0];
    assert_eq!(event["level"], "DEBUG");
    assert_eq!(event["result"], "created");
    let (again, events) = capture(|| case.make_request(2).unwrap());
    assert_eq!(first, again);
    assert_eq!(named(&events, "request.prepared")[0]["result"], "reused");

    let stored = case.snapshot().unwrap();
    assert_restore_is_logged_once(&stored);
    for (bytes, step, code) in damaged_snapshots(&stored) {
        assert_restore_fails_with_one_integrity_event(&bytes, step, code);
    }
    // Fuera de la restauración los rechazos vuelven a ser avisos.
    let bytes = tampered();
    let (_, events) = capture(|| verify_initial(&bytes).map(|_| ()));
    assert_eq!(named(&events, "signature.rejected")[0]["level"], "WARN");
}
fn assert_restore_is_logged_once(stored: &[u8]) {
    let (restored, events) = capture(|| ViewerCase::restore(stored));
    assert!(restored.is_ok());
    let event = named(&events, "case.restored")[0];
    assert_eq!(event["level"], "DEBUG");
    assert_eq!(event["entries"], 3);
    assert_eq!(event["positions"], 1);
    assert_eq!(event["pending"], 1);
    assert_eq!(event["count"], 0);
    assert!(
        events
            .iter()
            .all(|e| e["level"] != "WARN" && e["level"] != "ERROR")
    );
}
/// Instantáneas dañadas de una en una, con el paso y el código que deben salir.
fn damaged_snapshots(stored: &[u8]) -> Vec<(Vec<u8>, &'static str, &'static str)> {
    let snapshot: Value = serde_json::from_slice(stored).unwrap();
    let change = |edit: &dyn Fn(&mut Value)| {
        let mut snapshot = snapshot.clone();
        edit(&mut snapshot);
        serde_json::to_vec(&snapshot).unwrap()
    };
    vec![
        (b"[]".to_vec(), "snapshot_json", "PROTO_FORMAT"),
        (
            change(&|s| s["initial"] = String::from_utf8(tampered()).unwrap().into()),
            "initial_verify",
            "PROTO_SIGNATURE",
        ),
        (
            change(&|s| s["requests"][0][0] = 1.into()),
            "request_binding",
            "PROTO_REQUEST_MISMATCH",
        ),
        (
            change(&|s| {
                s["deliveries"] = serde_json::json!([String::from_utf8(GRANT.to_vec()).unwrap()])
            }),
            "delivery",
            "PROTO_REQUEST_MISMATCH",
        ),
        (
            change(&|s| s["comparison"] = 7.into()),
            "comparison",
            "PROTO_PROFILE",
        ),
    ]
}
fn assert_restore_fails_with_one_integrity_event(bytes: &[u8], step: &str, code: &str) {
    let (result, events) = capture(|| ViewerCase::restore(bytes).map(|_| ()));
    let failed = named(&events, "case.restore_failed");
    assert_eq!(failed.len(), 1, "{step}");
    assert_eq!(failed[0]["level"], "ERROR");
    assert_eq!(failed[0]["step"], step);
    assert_eq!(failed[0]["error_code"], code);
    assert_eq!(result.unwrap_err().code(), code);
    // El estado propio dañado no parece un archivo ajeno rechazado: un
    // único evento de integridad y ningún aviso de seguridad.
    let high: Vec<_> = events
        .iter()
        .filter(|e| e["level"] == "WARN" || e["level"] == "ERROR")
        .collect();
    assert_eq!(high.len(), 1, "{step}: {high:?}");
    if matches!(step, "initial_verify" | "delivery") {
        let inner = if step == "delivery" {
            named(&events, "delivery.rejected")
        } else {
            named(&events, "signature.rejected")
        };
        assert_eq!(inner.len(), 1, "{step}");
        assert_eq!(inner[0]["level"], "DEBUG");
    }
}
#[test]
fn log_preview_never_claims_an_incorporation() {
    let request = read_document(Document::Envelope, REQUEST).unwrap();
    let mut stored = case();
    stored
        .pending
        .insert(request["requestId"].as_str().unwrap().into(), 2);
    // La vista previa hace lo mismo que la incorporación sobre su copia.
    let mut candidate = stored.clone();
    let mut reference = stored.clone();
    let (result, events) = capture(|| candidate.preview_delivery(GRANT));
    assert_eq!(result, Ok(ImportResult::Applied));
    assert_eq!(reference.incorporate(GRANT), Ok(ImportResult::Applied));
    assert_eq!(
        *candidate.snapshot().unwrap(),
        *reference.snapshot().unwrap()
    );
    assert!(candidate.visible_lines() == reference.visible_lines());
    assert!(named(&events, "delivery.incorporated").is_empty());
    let previewed = named(&events, "delivery.previewed");
    assert_eq!(previewed.len(), 1);
    assert_eq!(previewed[0]["level"], "DEBUG");
    assert_eq!(previewed[0]["result"], "applied");
    assert_eq!(previewed[0]["bytes"], GRANT.len());
    assert!(
        events
            .iter()
            .all(|e| !matches!(e["level"].as_str(), Some("INFO" | "WARN" | "ERROR")))
    );
    // Un rechazo en la vista previa sigue siendo el mismo aviso.
    let mut blocked = case();
    let (result, events) = capture(|| blocked.preview_delivery(GRANT));
    assert_eq!(result, Err(Error::RequestMismatch));
    assert_eq!(named(&events, "delivery.rejected")[0]["level"], "WARN");
    assert!(named(&events, "delivery.previewed").is_empty());

    // La aplicación incorpora sin anunciarlo: lo anuncia quien guarda.
    let (result, events) = capture(|| stored.incorporate_unsaved(GRANT));
    assert_eq!(result, Ok(ImportResult::Applied));
    let found = named(&events, "delivery.incorporated");
    assert_eq!(found.len(), 1);
    assert_eq!(found[0]["level"], "DEBUG");
    assert_eq!(found[0]["result"], "applied");
    assert_eq!(found[0]["revision"], 1);
    assert_eq!(*stored.snapshot().unwrap(), *reference.snapshot().unwrap());
}
