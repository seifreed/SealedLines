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
