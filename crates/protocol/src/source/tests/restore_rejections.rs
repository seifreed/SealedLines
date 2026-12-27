//! Restaurar un expediente de emisión cuyas ampliaciones o historial guardados
//! no concuerdan con su recibo: cada alteración es un fallo de integridad con
//! su paso.
use super::*;
use crate::test_support::TestEntropy;

/// Identificador de petición con la forma del formato, sin azar.
pub(super) const OTHER_REQUEST: &str = "00000000-0000-4000-8000-000000000002";

/// Fuente de tres mensajes con la entrega inicial del 3 y una ampliación del
/// 2, el identificador de esa petición y su ampliación.
pub(super) fn granted_source() -> (SourceCase, String, Vec<u8>) {
    let (mut source, mut viewer, _) = delivered(3, &[3]);
    let request = viewer.make_request(2, &mut TestEntropy).unwrap();
    let grant = grant_of(&mut source, &request, APPROVE);
    (source, request_id(&request), grant)
}

pub(super) fn text(file: &[u8]) -> Value {
    String::from_utf8(file.to_vec()).unwrap().into()
}

/// Instantánea de `source` tras `edit`.
pub(super) fn damaged(source: &SourceCase, edit: impl Fn(&mut Value)) -> Vec<u8> {
    let mut snapshot: Value = serde_json::from_slice(&source.snapshot().unwrap()).unwrap();
    edit(&mut snapshot);
    serde_json::to_vec(&snapshot).unwrap()
}

/// La restauración falla con un único evento de integridad de ese paso.
pub(super) fn assert_restore_fails(bytes: &[u8], step: &str, error: Error) {
    let (result, events) = capture(|| SourceCase::restore(bytes).map(|_| ()));
    assert_eq!(result, Err(error), "{step}");
    let failed = named(&events, "case.restore_failed");
    assert_eq!(failed.len(), 1, "{step}");
    assert_eq!(failed[0]["level"], "ERROR");
    assert_eq!(failed[0]["step"], step);
    assert_eq!(failed[0]["error_code"], error.code());
    // Estado propio dañado: ningún otro aviso ni error.
    let high = events
        .iter()
        .filter(|e| e["level"] == "WARN" || e["level"] == "ERROR")
        .count();
    assert_eq!(high, 1, "{step}");
}

/// Ampliación de `grant` con el recibo firmado de nuevo por la misma clave
/// tras cambiarle el emisor: firmas válidas, pero es otro recibo.
pub(super) fn grant_of_another_receipt(source: &SourceCase, grant: &[u8]) -> Vec<u8> {
    let mut envelope: Value = serde_json::from_slice(grant).unwrap();
    let (_, payload) = read_compact(envelope["delivery"].as_str().unwrap()).unwrap();
    let mut delivery: Value = serde_json::from_slice(&payload).unwrap();
    let presentation = delivery["presentation"].as_str().unwrap().to_owned();
    let (receipt_jws, disclosures) = presentation.split_once('~').unwrap();
    let (_, bytes) = read_compact(receipt_jws).unwrap();
    let mut receipt: Value = serde_json::from_slice(&bytes).unwrap();
    receipt["iss"] = format!("urn:uuid:{OTHER_REQUEST}").into();
    let receipt = sign_as(source, "sealedlines+sd-jwt", &receipt);
    delivery["receiptId"] = Sha256Hasher.hash_b64(receipt.as_bytes()).into();
    delivery["presentation"] = format!("{receipt}~{disclosures}").into();
    envelope["delivery"] = sign_as(source, "sealedlines-delivery+jwt", &delivery).into();
    serde_json::to_vec(&envelope).unwrap()
}

#[test]
fn stored_grant_that_exposes_a_position_twice_is_rejected() {
    let (source, _, grant) = granted_source();
    // La misma ampliación, firmada de nuevo por la clave del expediente
    // como respuesta a otra petición: la posición 2 quedaría expuesta dos
    // veces.
    let mut envelope: Value = serde_json::from_slice(&grant).unwrap();
    let (mut delivery, _) = signed(&grant);
    delivery["requestId"] = OTHER_REQUEST.into();
    envelope["delivery"] = sign_as(&source, "sealedlines-delivery+jwt", &delivery).into();
    let again = serde_json::to_vec(&envelope).unwrap();
    let bytes = damaged(&source, |s| {
        s["grants"][OTHER_REQUEST] = text(&again);
        s["request_history"][OTHER_REQUEST] = 2.into();
    });
    assert_restore_fails(&bytes, "grant_duplicate", Error::AlreadyExposed);
}

#[test]
fn stored_grant_that_is_another_kind_of_envelope_is_rejected() {
    let (source, id, _) = granted_source();
    let initial = source.retry_export(None).unwrap().to_vec();
    let bytes = damaged(&source, |s| s["grants"][&id] = text(&initial));
    assert_restore_fails(&bytes, "grant_kind", Error::Profile);
}

#[test]
fn stored_grant_whose_signed_content_is_not_a_delivery_is_rejected() {
    let (source, id, _) = granted_source();
    let empty = sign_as(
        &source,
        "sealedlines-delivery+jwt",
        &json!({"v":1,"kind":"grant"}),
    );
    let envelope = serde_json::to_vec(&json!({"v":1,"kind":"grant","delivery":empty})).unwrap();
    let bytes = damaged(&source, |s| s["grants"][&id] = text(&envelope));
    assert_restore_fails(&bytes, "grant_payload", Error::Format);
}

#[test]
fn stored_grant_filed_under_another_request_is_rejected() {
    let (source, id, grant) = granted_source();
    let bytes = damaged(&source, |s| {
        s["grants"] = json!({ OTHER_REQUEST: text(&grant) });
        s["request_history"] = json!({ &id: 2, OTHER_REQUEST: 2 });
    });
    assert_restore_fails(&bytes, "grant_request", Error::RequestMismatch);
}

#[test]
fn stored_grant_signed_with_another_key_is_rejected() {
    let (source, id, _) = granted_source();
    let (stranger, _, _) = delivered(3, &[3]);
    // La ampliación de otro expediente para esta misma petición no sale por
    // la vía pública, que no deja elegir el identificador: se firma por
    // dentro.
    let foreign = stranger.delivery(&[2], Some(&id)).unwrap();
    let bytes = damaged(&source, |s| s["grants"][&id] = text(&foreign));
    assert_restore_fails(&bytes, "grant_verify", Error::Signature);
}

#[test]
fn stored_grant_of_another_receipt_signed_with_the_same_key_is_rejected() {
    let (source, id, grant) = granted_source();
    let other = grant_of_another_receipt(&source, &grant);
    let bytes = damaged(&source, |s| s["grants"][&id] = text(&other));
    assert_restore_fails(&bytes, "grant_receipt", Error::ReceiptConflict);
}

#[test]
fn stored_history_of_a_position_beyond_the_receipt_is_rejected() {
    let (source, _, _) = granted_source();
    let bytes = damaged(&source, |s| s["request_history"][OTHER_REQUEST] = 9.into());
    assert_restore_fails(&bytes, "history", Error::RequestMismatch);
}

/// Las negativas guardadas son posiciones del recibo: de la primera a la
/// última, las dos incluidas. La 0 no es ninguna posición.
#[test]
fn stored_denial_of_a_position_the_receipt_does_not_have_is_rejected() {
    let (source, _, _) = granted_source();
    for outside in [0, 4] {
        let bytes = damaged(&source, |s| s["denied"] = json!([outside]));
        assert_restore_fails(&bytes, "denied", Error::Profile);
    }
    let bytes = damaged(&source, |s| s["denied"] = json!([1, 3]));
    let restored = SourceCase::restore(&bytes).unwrap();
    assert_eq!(stored(&restored)["denied"], json!([1, 3]));
}

/// El historial admite hasta la última posición del recibo, esta incluida.
#[test]
fn stored_history_of_the_last_position_of_the_receipt_is_restored() {
    let (source, _, _) = granted_source();
    let bytes = damaged(&source, |s| s["request_history"][OTHER_REQUEST] = 3.into());
    let restored = SourceCase::restore(&bytes).unwrap();
    assert_eq!(stored(&restored)["request_history"][OTHER_REQUEST], 3);
}
