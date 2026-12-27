//! Reglas de una entrega: las que el esquema no expresa (orden de las
//! posiciones, tamaño del recibo y de cada revelación) y dos que sí expresa y
//! nadie repite (posiciones sin repetir y tamaño de la presentación). Todas
//! por la lectura del documento, que es por donde llega una entrega.
use super::*;
use crate::limits::{DISCLOSURE_LIMIT, ENCODED_HEADER_LIMIT, RECEIPT_LIMIT};

/// Tamaño máximo de la presentación de una entrega, que publica su esquema:
/// 8 MiB.
const PRESENTATION_LIMIT: usize = 8 * 1024 * 1024;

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

/// Las posiciones no se repiten y la presentación tiene su tamaño máximo:
/// las dos cosas las dice el esquema, y ningún lector las repite. Se
/// comprueban por la entrada, donde quien manda una entrega así recibe el
/// rechazo.
#[test]
fn delivery_with_a_repeated_position_or_a_presentation_above_its_limit_breaks_its_schema() {
    let mut repeated = example();
    repeated["slots"] = serde_json::json!([3, 3]);
    let repeated = serde_json::to_vec(&repeated).unwrap();
    assert_delivery_rejected(&repeated, "PROTO_FORMAT", None, Some("schema"));
    let long = with_presentation(|receipt, disclosures| {
        let fill = PRESENTATION_LIMIT + 1 - receipt.len() - disclosures.len() - 2;
        format!("{receipt}~{disclosures}{}~", "A".repeat(fill))
    });
    assert_eq!(presentation_length(&long), PRESENTATION_LIMIT + 1);
    assert_delivery_rejected(&long, "PROTO_FORMAT", None, Some("schema"));
}

/// Con dos defectos a la vez la entrega se rechaza por el que se comprueba
/// antes: el orden de las posiciones, después el identificador del recibo y
/// después el tamaño del recibo.
#[test]
fn delivery_with_two_defects_is_rejected_by_the_one_checked_first() {
    let unsorted = |delivery: &mut Value| delivery["slots"] = serde_json::json!([3, 1]);
    // El último carácter deja bits sobrantes: no es la forma canónica.
    let other_spelling = |delivery: &mut Value| {
        let id = delivery["receiptId"].as_str().unwrap();
        let (kept, _) = id.split_at(id.len() - 1);
        delivery["receiptId"] = format!("{kept}B").into();
    };
    let long_receipt = with_presentation(|receipt, disclosures| {
        let (header, rest) = receipt.split_once('.').unwrap();
        let long = "A".repeat(RECEIPT_LIMIT + 1 - receipt.len());
        format!("{header}{long}.{rest}~{disclosures}")
    });
    let mut first: Value = serde_json::from_slice(&long_receipt).unwrap();
    unsorted(&mut first);
    other_spelling(&mut first);
    let bytes = serde_json::to_vec(&first).unwrap();
    assert_delivery_rejected(&bytes, "PROTO_PROFILE", None, Some("slot_order"));
    let mut second: Value = serde_json::from_slice(&long_receipt).unwrap();
    other_spelling(&mut second);
    let bytes = serde_json::to_vec(&second).unwrap();
    assert_delivery_rejected(&bytes, "PROTO_FORMAT", None, Some("base64"));
    // Y solo, el recibo largo se rechaza por su tamaño.
    assert_delivery_rejected(&long_receipt, "PROTO_LIMIT", Some(RECEIPT_LIMIT), None);
}

/// Caracteres de la presentación de una entrega.
fn presentation_length(delivery: &[u8]) -> usize {
    let delivery: Value = serde_json::from_slice(delivery).unwrap();
    delivery["presentation"].as_str().unwrap().len()
}

/// Los tres límites son inclusivos: en el límite exacto la entrega se sigue
/// leyendo y se rechaza por lo siguiente que incumple, no por ese tamaño.
#[test]
fn delivery_parts_exactly_at_their_limits_are_still_read() {
    // Presentación de su tamaño máximo: lo que no cabe es su revelación.
    let filled = with_presentation(|receipt, disclosures| {
        let fill = PRESENTATION_LIMIT - receipt.len() - disclosures.len() - 2;
        format!("{receipt}~{disclosures}{}~", "A".repeat(fill))
    });
    assert_eq!(presentation_length(&filled), PRESENTATION_LIMIT);
    assert_delivery_rejected(&filled, "PROTO_LIMIT", Some(DISCLOSURE_LIMIT), None);
    // Recibo de su tamaño máximo: lo que no cabe es su cabecera, y lo dice
    // el JWS que la lleva.
    let receipt = with_presentation(|receipt, disclosures| {
        let (header, rest) = receipt.split_once('.').unwrap();
        let long = "A".repeat(RECEIPT_LIMIT - receipt.len());
        format!("{header}{long}.{rest}~{disclosures}")
    });
    let (result, events) = capture(|| read_document(Document::Delivery, &receipt).map(|_| ()));
    assert_eq!(result, Err(Error::Limit));
    let rejected = named(&events, "document.rejected");
    assert_eq!(rejected.len(), 1);
    assert_eq!(rejected[0]["kind"], "compact");
    assert_eq!(rejected[0]["limit"], ENCODED_HEADER_LIMIT);
    // Revelación de su tamaño máximo: se descodifica y no es un documento.
    let disclosure = with_presentation(|receipt, disclosures| {
        format!("{receipt}~{disclosures}{}~", "A".repeat(DISCLOSURE_LIMIT))
    });
    let (result, events) = capture(|| read_document(Document::Delivery, &disclosure).map(|_| ()));
    assert_eq!(result, Err(Error::Format));
    let rejected = named(&events, "document.rejected");
    assert_eq!(rejected.len(), 1);
    assert_eq!(rejected[0]["kind"], "disclosure");
}
