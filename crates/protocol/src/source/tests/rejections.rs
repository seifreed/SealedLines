//! Rechazos de seguridad de la fuente y de quien verifica sus entregas: cada
//! uno con su error y con el motivo que deja en el registro.
use super::*;
use crate::test_support::TestEntropy;

/// Identificador de petición con la forma del formato, sin azar.
const REQUEST_ID: &str = "00000000-0000-4000-8000-000000000001";

/// Sobre de una petición escrito a mano para el recibo de `source`.
fn request_for(source: &SourceCase, id: &str, slot: u16) -> Vec<u8> {
    serde_json::to_vec(&json!({
        "v": 1,
        "kind": "request",
        "receiptId": source.receipt_id(),
        "requestId": id,
        "slot": slot,
    }))
    .unwrap()
}

/// El intento deja un único aviso `event` con ese motivo y ese código.
fn assert_warned_once(events: &[Value], event: &str, reason: &str, code: &str) {
    let found = named(events, event);
    assert_eq!(found.len(), 1, "{reason}");
    assert_eq!(found[0]["level"], "WARN");
    assert_eq!(found[0]["reason"], reason);
    assert_eq!(found[0]["error_code"], code);
}

#[test]
fn second_initial_delivery_of_a_receipt_is_not_previewed() {
    let (source, _, _) = delivered(3, &[3]);
    let (result, events) = capture(|| source.preview_initial_now(&[1]).map(|_| ()));
    assert_eq!(result, Err(Error::AlreadyExposed));
    assert_warned_once(
        &events,
        "selection.rejected",
        "already_issued",
        "PROTO_ALREADY_EXPOSED",
    );
}

#[test]
fn request_of_another_receipt_is_a_conflict() {
    let (source, _, _) = delivered(3, &[3]);
    let (_, mut stranger, _) = delivered(3, &[3]);
    let request = stranger.make_request(2, &mut TestEntropy).unwrap();
    let (result, events) = capture(|| source.preview_request_now(&request).map(|_| ()));
    assert_eq!(result, Err(Error::ReceiptConflict));
    assert_warned_once(
        &events,
        "request.rejected",
        "receipt",
        "PROTO_RECEIPT_CONFLICT",
    );
}

/// Lo que ya está a la vista no se concede otra vez.
#[test]
fn request_of_a_position_already_delivered_is_rejected_as_exposed() {
    let (source, _, _) = delivered(3, &[3]);
    let request = request_for(&source, REQUEST_ID, 3);
    let (result, events) = capture(|| source.preview_request_now(&request).map(|_| ()));
    assert_eq!(result, Err(Error::AlreadyExposed));
    assert_warned_once(
        &events,
        "request.rejected",
        "already_exposed",
        "PROTO_ALREADY_EXPOSED",
    );
}

#[test]
fn request_beyond_the_receipt_is_rejected_by_its_slot() {
    let (source, _, _) = delivered(3, &[3]);
    let request = request_for(&source, REQUEST_ID, 9);
    let (result, events) = capture(|| source.preview_request_now(&request).map(|_| ()));
    assert_eq!(result, Err(Error::Profile));
    assert_warned_once(&events, "request.rejected", "slot", "PROTO_PROFILE");
}

/// El identificador de una petición ya concedida no sirve para pedir otra
/// posición, ni el de una denegada para una posición distinta de la suya.
#[test]
fn request_identifier_reused_for_another_position_is_rejected_by_the_history() {
    let (mut source, mut viewer, _) = delivered(4, &[4]);
    let granted = viewer.make_request(2, &mut TestEntropy).unwrap();
    grant_of(&mut source, &granted, APPROVE);
    let denied = viewer.make_request(3, &mut TestEntropy).unwrap();
    let preview = source.preview_request_now(&denied).unwrap();
    assert_eq!(source.decide_now(preview, Decision::Deny), Ok(None));
    for id in [request_id(&granted), request_id(&denied)] {
        let reused = request_for(&source, &id, 1);
        let (result, events) = capture(|| source.preview_request_now(&reused).map(|_| ()));
        assert_eq!(result, Err(Error::RequestMismatch));
        assert_warned_once(
            &events,
            "request.rejected",
            "history",
            "PROTO_REQUEST_MISMATCH",
        );
    }
}

#[test]
fn preview_of_another_case_is_stale_and_signs_nothing() {
    let (mut source, _, _) = delivered(3, &[3]);
    let (other, mut stranger, _) = delivered(3, &[3]);
    let request = stranger.make_request(2, &mut TestEntropy).unwrap();
    let foreign = other.preview_request_now(&request).unwrap();
    let before = source.revision();
    let (result, events) = capture(|| source.decide_now(foreign, APPROVE));
    assert_eq!(result, Err(Error::StalePreview));
    assert_warned_once(
        &events,
        "consent.stale_preview",
        "receipt",
        "PROTO_STALE_PREVIEW",
    );
    assert_eq!(source.revision(), before);
    assert_eq!(stored(&source)["grants"], json!({}));
}

/// Una segunda entrega inicial del mismo recibo, bien firmada, no amplía un
/// expediente: solo una ampliación pedida puede revelar más.
#[test]
fn second_initial_delivery_of_the_same_receipt_is_not_incorporated() {
    let (source, mut viewer, _) = delivered(3, &[3]);
    // Una segunda entrega inicial del mismo recibo no sale por la vía
    // pública, que la rechaza al pedir la vista: se firma aparte.
    let second = signed_delivery(&source, &[1, 3], None);
    let before = viewer.visible_lines();
    let (result, events) = capture(|| viewer.incorporate(&second));
    assert_eq!(result, Err(Error::ReceiptConflict));
    assert_warned_once(
        &events,
        "delivery.rejected",
        "second_initial",
        "PROTO_RECEIPT_CONFLICT",
    );
    assert!(viewer.visible_lines() == before);
}

/// Lo mismo cuando quien llama ya verificó la entrega inicial y pregunta al
/// expediente si es la suya: la que lo abrió lo es; otra del mismo recibo o
/// la de otro recibo se rechazan como al incorporarlas, con su motivo, y sin
/// verificarlas otra vez.
#[test]
fn verified_initial_delivery_is_held_only_by_the_case_it_opened() {
    let (source, viewer, initial) = delivered(3, &[3]);
    let held = |bytes: &[u8]| {
        let verified = verify_initial(bytes).unwrap();
        capture(|| viewer.holds_initial(&verified))
    };
    let (result, events) = held(&initial);
    assert_eq!(result, Ok(()));
    assert!(events.is_empty(), "{events:?}");
    // Tampoco aquí hay vía pública para la segunda entrega inicial.
    let second = signed_delivery(&source, &[1, 3], None);
    let (result, events) = held(&second);
    assert_eq!(result, Err(Error::ReceiptConflict));
    assert_eq!(events.len(), 1);
    assert_warned_once(
        &events,
        "delivery.rejected",
        "second_initial",
        "PROTO_RECEIPT_CONFLICT",
    );
    let (_, _, foreign) = delivered(3, &[3]);
    let (result, events) = held(&foreign);
    assert_eq!(result, Err(Error::ReceiptConflict));
    assert_eq!(events.len(), 1);
    assert_warned_once(
        &events,
        "delivery.rejected",
        "receipt",
        "PROTO_RECEIPT_CONFLICT",
    );
}

/// Entrega de `file` firmada de nuevo por la fuente tras `edit`: la firma
/// exterior es válida y solo lo que declara puede rechazarla.
fn resigned(source: &SourceCase, file: &[u8], edit: impl Fn(&mut Value)) -> Vec<u8> {
    let mut envelope: Value = serde_json::from_slice(file).unwrap();
    let (_, payload) = read_compact(envelope["delivery"].as_str().unwrap()).unwrap();
    let mut payload: Value = serde_json::from_slice(&payload).unwrap();
    edit(&mut payload);
    envelope["delivery"] = sign_as(source, "sealedlines-delivery+jwt", &payload).into();
    serde_json::to_vec(&envelope).unwrap()
}

/// La verificación deja un único aviso con ese paso y ese código.
fn assert_verification_rejected(bytes: &[u8], step: &str, error: Error) {
    let (result, events) = capture(|| verify_initial(bytes).map(|_| ()));
    assert_eq!(result, Err(error));
    let found = named(&events, "signature.rejected");
    assert_eq!(found.len(), 1, "{step}");
    assert_eq!(found[0]["level"], "WARN");
    assert_eq!(found[0]["step"], step);
    assert_eq!(found[0]["error_code"], error.code());
    assert!(named(&events, "signature.verified").is_empty());
}

/// El sobre dice que es la entrega inicial y lo firmado declara una
/// ampliación: la clave del sobre firmó otra cosa que la que el sobre anuncia.
#[test]
fn initial_envelope_carrying_a_signed_grant_is_rejected_by_its_kind() {
    let (source, _, initial) = delivered(3, &[3]);
    let bytes = resigned(&source, &initial, |delivery| {
        delivery["kind"] = "grant".into();
        delivery["requestId"] = REQUEST_ID.into();
    });
    assert_verification_rejected(&bytes, "kind", Error::Profile);
}

/// Y al revés: un sobre de ampliación cuya entrega firmada declara ser la
/// inicial no se incorpora, aunque la firme la clave del expediente.
#[test]
fn grant_envelope_carrying_a_signed_initial_is_rejected_by_its_kind() {
    let (mut source, mut viewer, _) = delivered(3, &[3]);
    let request = viewer.make_request(2, &mut TestEntropy).unwrap();
    let grant = grant_of(&mut source, &request, APPROVE);
    let bytes = resigned(&source, &grant, |delivery| {
        delivery["kind"] = "initial".into();
        delivery.as_object_mut().unwrap().remove("requestId");
    });
    let before = viewer.visible_lines();
    let (result, events) = capture(|| viewer.incorporate(&bytes));
    assert_eq!(result, Err(Error::Profile));
    let found = named(&events, "signature.rejected");
    assert_eq!(found.len(), 1);
    assert_eq!(found[0]["level"], "WARN");
    assert_eq!(found[0]["step"], "kind");
    assert_eq!(found[0]["error_code"], "PROTO_PROFILE");
    assert!(named(&events, "signature.verified").is_empty());
    assert!(viewer.visible_lines() == before);
}

/// Una entrega firmada con el tipo JOSE del recibo no es una entrega: el
/// tipo distingue qué se firmó, y la misma clave firma las dos cosas.
#[test]
fn delivery_signed_with_the_type_of_a_receipt_is_rejected_by_its_type() {
    let (source, _, initial) = delivered(3, &[3]);
    let mut envelope: Value = serde_json::from_slice(&initial).unwrap();
    let (_, payload) = read_compact(envelope["delivery"].as_str().unwrap()).unwrap();
    let payload: Value = serde_json::from_slice(&payload).unwrap();
    envelope["delivery"] = sign_as(&source, "sealedlines+sd-jwt", &payload).into();
    let bytes = serde_json::to_vec(&envelope).unwrap();
    let (result, events) = capture(|| verify_initial(&bytes).map(|_| ()));
    assert_eq!(result, Err(Error::Profile));
    let found = named(&events, "signature.rejected");
    assert_eq!(found.len(), 1);
    assert_eq!(found[0]["level"], "WARN");
    assert_eq!(found[0]["step"], "outer_jws");
    assert_eq!(found[0]["reason"], "typ");
    assert!(named(&events, "signature.verified").is_empty());
}

#[test]
fn delivery_declaring_another_receipt_identifier_is_a_conflict() {
    let (source, _, initial) = delivered(3, &[3]);
    let declared = Sha256Hasher.hash_b64(b"otro recibo sintetico");
    let bytes = resigned(&source, &initial, |delivery| {
        delivery["receiptId"] = declared.clone().into();
    });
    assert_verification_rejected(&bytes, "receipt_id", Error::ReceiptConflict);
}

/// Una revelación que el recibo no compromete no se acepta aunque la entrega
/// la declare y vaya bien firmada.
#[test]
fn disclosure_the_receipt_does_not_commit_to_is_rejected() {
    let (source, _, initial) = delivered(3, &[3]);
    let (_, _, foreign) = delivered(3, &[2]);
    let (foreign, _) = signed(&foreign);
    let stray = foreign["presentation"]
        .as_str()
        .unwrap()
        .split('~')
        .nth(1)
        .unwrap()
        .to_owned();
    let bytes = resigned(&source, &initial, |delivery| {
        let own = delivery["presentation"].as_str().unwrap().to_owned();
        delivery["presentation"] = format!("{own}{stray}~").into();
        delivery["slots"] = json!([2, 3]);
    });
    assert_verification_rejected(&bytes, "sd_jwt", Error::Profile);
}

/// Una ampliación de otro recibo no entra aunque la firme la misma clave y
/// responda, con su identificador, a una petición pendiente de este.
#[test]
fn grant_of_another_receipt_signed_by_the_same_key_is_a_conflict() {
    let (mut source, mut viewer, _) = delivered(3, &[3]);
    let request = viewer.make_request(2, &mut TestEntropy).unwrap();
    let grant = grant_of(&mut source, &request, APPROVE);
    let foreign = super::restore_rejections::grant_of_another_receipt(&source, &grant);
    let before = viewer.snapshot().unwrap();
    let (result, events) = capture(|| viewer.incorporate(&foreign));
    assert_eq!(result, Err(Error::ReceiptConflict));
    let rejected = named(&events, "delivery.rejected");
    assert_eq!(rejected.len(), 1);
    assert_eq!(rejected[0]["reason"], "receipt");
    assert_eq!(*viewer.snapshot().unwrap(), *before);
    // La suya, después, entra.
    assert_eq!(viewer.incorporate(&grant), Ok(ImportResult::Applied));
}
