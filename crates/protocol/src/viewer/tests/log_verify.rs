//! Registro de la verificación de la entrega inicial.
use super::*;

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
    assert!(event["bytes"].as_u64().unwrap() > 0);
    assert!(
        events
            .iter()
            .all(|e| e["level"] != "WARN" && e["level"] != "ERROR")
    );
}

#[test]
fn log_tampered_delivery_is_one_warning_naming_the_outer_signature() {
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
    assert_eq!(event["message"], "Entrega rechazada en la verificación");
    assert!(events.iter().all(|e| e["level"] != "ERROR"));
    assert!(named(&events, "signature.verified").is_empty());
}

#[test]
fn log_each_failed_check_leaves_its_own_step_and_code() {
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
fn log_rejection_outside_a_restore_is_a_warning() {
    // Un archivo ajeno rechazado es un aviso, no un detalle.
    let bytes = tampered();
    let (_, events) = capture(|| verify_initial(&bytes).map(|_| ()));
    assert_eq!(named(&events, "signature.rejected")[0]["level"], "WARN");
}
