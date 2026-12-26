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

/// Lo que rechaza un documento de dentro (el recibo, una revelación) consta
/// una vez y lo dice ese documento: la entrega que lo lleva no lo repite.
#[test]
fn log_delivery_with_a_bad_receipt_or_disclosure_is_reported_once_by_the_inner_document() {
    compile_schemas_outside_any_capture();
    let encoded = |json: &str| BASE64_URL_SAFE_NO_PAD.encode(json);
    let bad_receipt = with_presentation(|receipt, disclosures| {
        let (_, rest) = receipt.split_once('.').unwrap();
        format!("{}.{rest}~{disclosures}", encoded(r#"{"alg":"none"}"#))
    });
    let bad_disclosure = with_presentation(|receipt, disclosures| {
        format!("{receipt}~{disclosures}{}~", encoded("[1]"))
    });
    for (bytes, kind) in [(bad_receipt, "header"), (bad_disclosure, "disclosure")] {
        let (result, events) = capture(|| read_document(Document::Delivery, &bytes).map(|_| ()));
        assert_eq!(result, Err(Error::Format), "{kind}");
        let rejected = named(&events, "document.rejected");
        assert_eq!(rejected.len(), 1, "{kind}: {rejected:?}");
        assert_eq!(rejected[0]["kind"], kind);
        assert_eq!(rejected[0]["reason"], "schema", "{kind}");
    }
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

/// Error y límite con los que la regla propia rechaza la entrega del ejemplo
/// tras `edit`, sin pasar por el esquema.
fn own_refusal(edit: impl Fn(&mut Value)) -> (Error, Option<usize>, Option<&'static str>) {
    let mut delivery = example();
    edit(&mut delivery);
    let rejection = super::super::delivery::validate(&delivery).err().unwrap();
    (rejection.error, rejection.limit, rejection.reason)
}

/// Las posiciones van en orden estricto: repetir una también lo rompe.
#[test]
fn delivery_with_a_repeated_position_is_out_of_order() {
    assert_eq!(
        own_refusal(|delivery| delivery["slots"] = serde_json::json!([3, 3])),
        (Error::Profile, None, Some("slot_order"))
    );
}

/// Los tres límites son inclusivos: en el límite exacto la entrega se sigue
/// leyendo y se rechaza por lo siguiente que incumple, no por ese tamaño.
#[test]
fn delivery_parts_exactly_at_their_limits_are_still_read() {
    let presentation = |edit: &dyn Fn(&str, &str) -> String| {
        let delivery: Value = serde_json::from_slice(&with_presentation(edit)).unwrap();
        delivery["presentation"].clone()
    };
    // Presentación de su tamaño máximo: lo que no cabe es su revelación.
    let filled = presentation(&|receipt, disclosures| {
        let fill = PRESENTATION_LIMIT - receipt.len() - disclosures.len() - 2;
        format!("{receipt}~{disclosures}{}~", "A".repeat(fill))
    });
    assert_eq!(filled.as_str().unwrap().len(), PRESENTATION_LIMIT);
    assert_eq!(
        own_refusal(|delivery| delivery["presentation"] = filled.clone()),
        (Error::Limit, Some(DISCLOSURE_LIMIT), None)
    );
    // Recibo de su tamaño máximo: lo que no cabe es su cabecera.
    let receipt = presentation(&|receipt, disclosures| {
        let (header, rest) = receipt.split_once('.').unwrap();
        let long = "A".repeat(RECEIPT_LIMIT - receipt.len());
        format!("{header}{long}.{rest}~{disclosures}")
    });
    let (error, limit, _) = own_refusal(|delivery| delivery["presentation"] = receipt.clone());
    assert_eq!(error, Error::Limit);
    assert_ne!(limit, Some(RECEIPT_LIMIT));
    // Revelación de su tamaño máximo: se descodifica y no es un documento.
    let disclosure = presentation(&|receipt, disclosures| {
        format!("{receipt}~{disclosures}{}~", "A".repeat(DISCLOSURE_LIMIT))
    });
    let (error, _, _) = own_refusal(|delivery| delivery["presentation"] = disclosure.clone());
    assert_eq!(error, Error::Format);
}
