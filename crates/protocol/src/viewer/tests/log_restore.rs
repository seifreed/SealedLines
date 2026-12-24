//! Registro de las peticiones y de restaurar un expediente guardado.
use super::*;
use crate::test_support::TestEntropy;

/// Instantánea de un expediente con una petición pendiente.
fn stored_case() -> Vec<u8> {
    let mut case = case();
    case.make_request(2, &mut TestEntropy).unwrap();
    case.snapshot().unwrap().to_vec()
}

#[test]
fn log_first_request_for_a_position_is_created() {
    let mut case = case();
    let (_, events) = capture(|| case.make_request(2, &mut TestEntropy).unwrap());
    let event = named(&events, "request.prepared")[0];
    assert_eq!(event["level"], "DEBUG");
    assert_eq!(event["result"], "created");
}

#[test]
fn log_repeated_request_for_a_position_is_reused() {
    let mut case = case();
    let first = case.make_request(2, &mut TestEntropy).unwrap();
    let (again, events) = capture(|| case.make_request(2, &mut TestEntropy).unwrap());
    assert_eq!(first, again);
    assert_eq!(named(&events, "request.prepared")[0]["result"], "reused");
}

#[test]
fn log_restore_of_a_valid_snapshot_is_one_debug_event_with_counts() {
    let stored = stored_case();
    let stored = stored.as_slice();
    let (restored, events) = capture(|| ViewerCase::restore(stored));
    assert!(restored.is_ok());
    assert_eq!(named(&events, "case.restored").len(), 1);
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
        // No cabe en la columna entera con signo del almacén.
        (
            change(&|s| s["revision"] = u64::MAX.into()),
            "revision",
            "PROTO_PROFILE",
        ),
    ]
}

#[test]
fn log_restore_of_a_damaged_snapshot_is_one_integrity_error_with_its_step() {
    for (bytes, step, code) in damaged_snapshots(&stored_case()) {
        assert_restore_fails_with_one_integrity_event(&bytes, step, code);
    }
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

fn text(file: &[u8]) -> Value {
    String::from_utf8(file.to_vec()).unwrap().into()
}

/// Instantánea del expediente del ejemplo con esas peticiones y entregas
/// guardadas.
fn stored_with(requests: &Value, deliveries: &[&[u8]]) -> Vec<u8> {
    let mut snapshot: Value = serde_json::from_slice(&stored_case()).unwrap();
    snapshot["requests"] = requests.clone();
    snapshot["deliveries"] = deliveries.iter().map(|file| text(file)).collect();
    serde_json::to_vec(&snapshot).unwrap()
}

/// La petición del ejemplo, que pide la posición 2, tal como se guarda.
fn example_request(active: bool) -> Value {
    serde_json::json!([[2, text(REQUEST), active]])
}

#[test]
fn stored_request_and_its_grant_are_restored_together() {
    let stored = stored_with(&example_request(true), &[GRANT]);
    let restored = ViewerCase::restore(&stored).unwrap();
    assert_eq!(revealed(&restored), [2, 3]);
}

#[test]
fn stored_request_that_is_not_a_readable_envelope_fails_the_restore() {
    let stored = stored_with(&serde_json::json!([[2, "{}", true]]), &[]);
    assert_restore_fails_with_one_integrity_event(&stored, "request_document", "PROTO_FORMAT");
}

#[test]
fn stored_request_that_is_a_delivery_fails_the_restore() {
    let stored = stored_with(&serde_json::json!([[2, text(INITIAL), true]]), &[]);
    assert_restore_fails_with_one_integrity_event(
        &stored,
        "request_binding",
        "PROTO_REQUEST_MISMATCH",
    );
}

/// Dos peticiones guardadas no comparten identificador, esté o no cancelada
/// alguna: una ampliación no sabría a cuál responde.
#[test]
fn stored_requests_sharing_an_identifier_fail_the_restore() {
    let mut first: Value = serde_json::from_slice(REQUEST).unwrap();
    first["slot"] = 1.into();
    let first = serde_json::to_vec(&first).unwrap();
    for cancelled in [false, true] {
        let requests = serde_json::json!([[1, text(&first), !cancelled], [2, text(REQUEST), true]]);
        let stored = stored_with(&requests, &[]);
        assert_restore_fails_with_one_integrity_event(
            &stored,
            "request_duplicate",
            "PROTO_REQUEST_MISMATCH",
        );
    }
}

#[test]
fn stored_delivery_repeated_fails_the_restore() {
    let stored = stored_with(&example_request(true), &[GRANT, GRANT]);
    let (result, events) = capture(|| ViewerCase::restore(&stored).map(|_| ()));
    assert_eq!(result, Err(Error::Profile));
    let failed = named(&events, "case.restore_failed");
    assert_eq!(failed.len(), 1);
    assert_eq!(failed[0]["step"], "delivery_duplicate");
    assert_eq!(failed[0]["error_code"], "PROTO_PROFILE");
}

/// Una petición cancelada no espera ampliación: una entrega guardada no puede
/// haberla satisfecho, porque cancelar exige que la posición siga privada.
#[test]
fn stored_grant_of_a_cancelled_request_fails_the_restore() {
    let stored = stored_with(&example_request(false), &[GRANT]);
    assert_restore_fails_with_one_integrity_event(&stored, "delivery", "PROTO_REQUEST_MISMATCH");
}
