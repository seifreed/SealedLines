//! Registro de restaurar un expediente del emisor: éxito y fallos de integridad.
use super::*;
use crate::test_support::TestEntropy;

/// Instantánea de una fuente con una entrega inicial y una ampliación.
fn stored_source() -> Vec<u8> {
    let mut source = source(3);
    let initial = source
        .decide_now(source.preview_initial_now(&[3]).unwrap(), APPROVE)
        .unwrap()
        .unwrap();
    let mut viewer = ViewerCase::open(verify_initial(&initial).unwrap());
    let request = viewer.make_request(2, &mut TestEntropy).unwrap();
    source
        .decide_now(source.preview_request_now(&request).unwrap(), APPROVE)
        .unwrap();
    source.snapshot().unwrap().to_vec()
}

#[test]
fn log_restore_of_a_valid_snapshot_is_one_debug_event_with_counts() {
    let stored = stored_source();
    let (restored, events) = capture(|| SourceCase::restore(&stored));
    assert!(restored.is_ok());
    assert_eq!(named(&events, "case.restored").len(), 1);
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
}

/// Cada alteración de la instantánea se registra una vez con su paso.
#[test]
fn log_restore_of_a_damaged_snapshot_is_one_error_naming_its_step() {
    let stored = stored_source();
    let stored = stored.as_slice();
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
        // Un campo que la instantánea no tiene: lo guardado no es de fiar.
        (
            change(&|s| s["sobra"] = json!(1)),
            "snapshot_json",
            "PROTO_FORMAT",
        ),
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
