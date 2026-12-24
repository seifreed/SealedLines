//! Reglas de una entrega que el esquema no expresa: orden de las posiciones y
//! tamaño de la presentación, del recibo y de cada revelación.
use super::*;
use crate::limits::{DISCLOSURE_LIMIT, PRESENTATION_LIMIT, RECEIPT_LIMIT};

/// Contenido firmado de la entrega del ejemplo, sin comprobar su firma.
fn example() -> Value {
    let envelope = read_document(Document::Envelope, INITIAL).unwrap();
    let (_, payload) = read_compact(envelope["delivery"].as_str().unwrap()).unwrap();
    serde_json::from_slice(&payload).unwrap()
}

/// La entrega del ejemplo con otra presentación: `edit` recibe el recibo y
/// las revelaciones de la original.
fn with_presentation(edit: impl Fn(&str, &str) -> String) -> Vec<u8> {
    let mut delivery = example();
    let presentation = delivery["presentation"].as_str().unwrap().to_owned();
    let (receipt, disclosures) = presentation.split_once('~').unwrap();
    delivery["presentation"] = edit(receipt, disclosures).into();
    serde_json::to_vec(&delivery).unwrap()
}

/// La entrega se rechaza una sola vez, con ese código y esa evidencia.
fn assert_delivery_rejected(bytes: &[u8], code: &str, limit: Option<usize>, reason: Option<&str>) {
    compile_schemas_outside_any_capture();
    let (result, events) = capture(|| read_document(Document::Delivery, bytes).map(|_| ()));
    assert_eq!(result.unwrap_err().code(), code);
    let rejected = named(&events, "document.rejected");
    assert_eq!(rejected.len(), 1);
    assert_eq!(rejected[0]["kind"], "delivery");
    assert_eq!(rejected[0]["error_code"], code);
    assert_eq!(
        rejected[0].get("limit").and_then(Value::as_u64),
        limit.map(|limit| u64::try_from(limit).unwrap())
    );
    assert_eq!(rejected[0].get("reason").and_then(Value::as_str), reason);
}

#[test]
fn example_delivery_is_read_as_it_is() {
    let bytes = serde_json::to_vec(&example()).unwrap();
    assert!(read_document(Document::Delivery, &bytes).is_ok());
}

#[test]
fn delivery_with_positions_out_of_order_is_a_profile_error() {
    let mut delivery = example();
    delivery["slots"] = serde_json::json!([3, 1]);
    let bytes = serde_json::to_vec(&delivery).unwrap();
    assert_delivery_rejected(&bytes, "PROTO_PROFILE", None, Some("slot_order"));
}

#[test]
fn delivery_with_a_receipt_above_its_limit_is_a_limit_error() {
    let bytes = with_presentation(|receipt, disclosures| {
        let (header, rest) = receipt.split_once('.').unwrap();
        let long = "A".repeat(RECEIPT_LIMIT + 1 - receipt.len());
        format!("{header}{long}.{rest}~{disclosures}")
    });
    assert_delivery_rejected(&bytes, "PROTO_LIMIT", Some(RECEIPT_LIMIT), None);
}

#[test]
fn delivery_with_a_disclosure_above_its_limit_is_a_limit_error() {
    let bytes = with_presentation(|receipt, disclosures| {
        let long = "A".repeat(DISCLOSURE_LIMIT + 1);
        format!("{receipt}~{disclosures}{long}~")
    });
    assert_delivery_rejected(&bytes, "PROTO_LIMIT", Some(DISCLOSURE_LIMIT), None);
}

/// El esquema ya acota la presentación al mismo tamaño, así que por el camino
/// normal el rechazo es de formato; la regla propia sigue ahí por si el
/// esquema cambiara, y se comprueba directamente.
#[test]
fn delivery_with_a_presentation_above_its_limit_is_rejected_twice_over() {
    let bytes = with_presentation(|receipt, disclosures| {
        let long = "A".repeat(PRESENTATION_LIMIT);
        format!("{receipt}~{disclosures}{long}~")
    });
    assert_delivery_rejected(&bytes, "PROTO_FORMAT", None, Some("schema"));
    let value: Value = serde_json::from_slice(&bytes).unwrap();
    let rejection = super::super::delivery::validate(&value).err().unwrap();
    assert_eq!(rejection.error, Error::Limit);
    assert_eq!(rejection.limit, Some(PRESENTATION_LIMIT));
}
