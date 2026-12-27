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
        // Un campo que la instantánea no tiene: lo guardado no es de fiar.
        (
            change(&|s| s["sobra"] = 1.into()),
            "snapshot_json",
            "PROTO_FORMAT",
        ),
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
        // El detalle dice que lo rechazado es estado propio, no un archivo.
        let (inner, message) = if step == "delivery" {
            (
                named(&events, "delivery.rejected"),
                "Entrega guardada no incorporada al restaurar",
            )
        } else {
            (
                named(&events, "signature.rejected"),
                "Estado guardado rechazado en la verificación",
            )
        };
        assert_eq!(inner.len(), 1, "{step}");
        assert_eq!(inner[0]["level"], "DEBUG");
        assert_eq!(inner[0]["message"], message);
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

/// La petición del ejemplo con un campo cambiado, como texto guardado.
fn example_request_with(field: &str, value: Value) -> Value {
    let mut request: Value = serde_json::from_slice(REQUEST).unwrap();
    request[field] = value;
    text(&serde_json::to_vec(&request).unwrap())
}

/// Una petición guardada es de este recibo, de una posición que el recibo
/// tiene y que sigue privada, y la única de esa posición. Cada caso incumple
/// una sola de esas condiciones.
#[test]
fn stored_request_that_does_not_belong_where_it_is_kept_fails_the_restore() {
    let foreign = "556Dnf6bUWrnYAxSMNzXhS75-YneQ-iTTXvSJP_k1bQ";
    let second = "0b1e7a52-3c1d-4f0a-8a53-2f6d1c9e4b70";
    let cases = [
        (
            "otro recibo",
            serde_json::json!([[2, example_request_with("receiptId", foreign.into()), true]]),
        ),
        (
            "posición que el recibo no tiene",
            serde_json::json!([[4, example_request_with("slot", 4.into()), true]]),
        ),
        (
            "posición ya revelada",
            serde_json::json!([[3, example_request_with("slot", 3.into()), true]]),
        ),
        (
            "segunda petición de la posición",
            serde_json::json!([
                [2, text(REQUEST), true],
                [2, example_request_with("requestId", second.into()), true]
            ]),
        ),
    ];
    for (case, requests) in cases {
        let stored = stored_with(&requests, &[]);
        let (result, events) = capture(|| ViewerCase::restore(&stored).map(|_| ()));
        assert_eq!(result, Err(Error::RequestMismatch), "{case}");
        let failed = named(&events, "case.restore_failed");
        assert_eq!(failed.len(), 1, "{case}");
        assert_eq!(failed[0]["step"], "request_binding", "{case}");
    }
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

/// Una petición guardada puede ser de la última posición del recibo.
#[test]
fn stored_request_for_the_last_position_of_the_receipt_is_restored() {
    let mut case = ViewerCase::open(verify_initial(INITIAL_V2).unwrap());
    let last = u16::try_from(case.visible_lines().len()).unwrap();
    assert_eq!(last, 16);
    case.make_request(last, &mut TestEntropy).unwrap();
    let restored = ViewerCase::restore(&case.snapshot().unwrap()).unwrap();
    assert_eq!(restored.request_states(), [(last, RequestState::Pending)]);
    assert_eq!(restored.request_id(last), case.request_id(last));
}

/// La revisión guardada se restaura tal cual: es la que el almacén compara
/// al guardar de nuevo.
#[test]
fn stored_revision_is_restored_as_it_was_left() {
    let mut snapshot: Value = serde_json::from_slice(&stored_case()).unwrap();
    snapshot["revision"] = 7.into();
    let stored = serde_json::to_vec(&snapshot).unwrap();
    let (restored, events) = capture(|| ViewerCase::restore(&stored));
    assert_eq!(restored.unwrap().revision(), 7);
    assert_eq!(named(&events, "case.restored")[0]["revision"], 7);
}

/// El cotejo guardado se restaura tal como quedó: pendiente, coincide o no
/// coincide. Un expediente en pausa no vuelve abierto.
#[test]
fn stored_comparison_is_restored_as_it_was_left() {
    let restored = |case: &ViewerCase| {
        ViewerCase::restore(&case.snapshot().unwrap())
            .unwrap()
            .comparison()
    };
    let mut case = case();
    assert_eq!(restored(&case), Comparison::Pending);
    case.compare_receipt("otra referencia");
    assert_eq!(restored(&case), Comparison::Mismatch);
    let own = case.receipt_id().to_owned();
    case.compare_receipt(&own);
    assert_eq!(restored(&case), Comparison::Matched);
}

/// El cotejo se guarda con un número fijo: lo leen expedientes guardados
/// por versiones anteriores.
#[test]
fn stored_comparison_keeps_its_published_codes() {
    let stored = |case: &ViewerCase| {
        let snapshot: Value = serde_json::from_slice(&case.snapshot().unwrap()).unwrap();
        snapshot["comparison"].clone()
    };
    let mut case = case();
    assert_eq!(stored(&case), 0);
    let own = case.receipt_id().to_owned();
    case.compare_receipt(&own);
    assert_eq!(stored(&case), 1);
    case.compare_receipt("otra referencia");
    assert_eq!(stored(&case), 2);
}

/// Con dos daños a la vez, el fallo de integridad es el del paso que se
/// comprueba antes: la entrega inicial, las peticiones, las entregas, la
/// revisión y el cotejo, en ese orden.
#[test]
fn stored_case_damaged_twice_fails_at_the_step_that_is_checked_first() {
    let snapshot: Value = serde_json::from_slice(&stored_case()).unwrap();
    type Damage = (&'static str, &'static str, fn(&mut Value));
    let damages: [Damage; 5] = [
        ("initial_verify", "PROTO_SIGNATURE", |s| {
            s["initial"] = String::from_utf8(tampered()).unwrap().into();
        }),
        ("request_binding", "PROTO_REQUEST_MISMATCH", |s| {
            s["requests"][0][0] = 1.into();
        }),
        ("delivery", "PROTO_REQUEST_MISMATCH", |s| {
            s["deliveries"] = serde_json::json!([String::from_utf8(GRANT.to_vec()).unwrap()]);
        }),
        ("revision", "PROTO_PROFILE", |s| {
            s["revision"] = u64::MAX.into()
        }),
        ("comparison", "PROTO_PROFILE", |s| {
            s["comparison"] = 7.into()
        }),
    ];
    for (at, (step, code, first)) in damages.iter().enumerate() {
        for (later_step, _, later) in damages.iter().skip(at + 1) {
            let mut damaged = snapshot.clone();
            first(&mut damaged);
            later(&mut damaged);
            let bytes = serde_json::to_vec(&damaged).unwrap();
            let (result, events) = capture(|| ViewerCase::restore(&bytes).map(|_| ()));
            let pair = format!("{step} y {later_step}");
            assert_eq!(result.unwrap_err().code(), *code, "{pair}");
            let failed = named(&events, "case.restore_failed");
            assert_eq!(failed.len(), 1, "{pair}");
            assert_eq!(failed[0]["step"], *step, "{pair}");
        }
    }
}

/// Una petición guardada que no es de donde está se rechaza por eso antes
/// de mirar si su identificador se repite.
#[test]
fn stored_request_out_of_place_is_named_before_its_identifier_is_compared() {
    let mut first: Value = serde_json::from_slice(REQUEST).unwrap();
    first["slot"] = 1.into();
    let first = serde_json::to_vec(&first).unwrap();
    // La segunda comparte identificador con la primera y, además, se guarda
    // bajo una posición que no es la que pide.
    let requests = serde_json::json!([[1, text(&first), true], [3, text(REQUEST), true]]);
    let stored = stored_with(&requests, &[]);
    assert_restore_fails_with_one_integrity_event(
        &stored,
        "request_binding",
        "PROTO_REQUEST_MISMATCH",
    );
}
