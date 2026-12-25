//! Defensa en profundidad de la presentación del recibo. El esquema de la
//! entrega ya rechaza estas formas antes de llegar aquí (la presentación
//! termina en `~` y solo lleva revelaciones), así que se comprueban
//! directamente: si el esquema se relajara, el verificador las seguiría
//! rechazando.
use super::*;
use sealedlines_diagnostics::testing::{capture, named};

const INITIAL: &[u8] = include_bytes!("../../../../../examples/interop/01-inicial.slines");
const REQUEST: &[u8] = include_bytes!("../../../../../examples/interop/02-pedir-contexto.slines");

/// Clave pública y contenido firmado de la entrega del ejemplo.
fn example() -> (Value, Value) {
    let envelope = Envelope::read(INITIAL).unwrap();
    let (_, payload) = read_compact(envelope.delivery().unwrap()).unwrap();
    let delivery = read_document(Document::Delivery, &payload).unwrap();
    (envelope.key().unwrap().clone(), delivery)
}

/// Verificador del recibo con la clave del ejemplo.
fn receipt_verifier(key: &Value) -> JoseVerifier {
    JoseVerifier {
        key: decoding_key(key, Origin::External).unwrap(),
        part: SignedPart::Receipt,
        origin: Origin::External,
    }
}

/// La entrega del ejemplo con otra presentación.
fn with_presentation(edit: impl Fn(&str) -> String) -> (Value, Value) {
    let (key, mut delivery) = example();
    let presentation = edit(delivery["presentation"].as_str().unwrap());
    delivery["presentation"] = presentation.into();
    (key, delivery)
}

/// El recibo se rechaza con un único aviso de ese paso.
fn assert_receipt_rejected(key: &Value, delivery: &Value, step: &str) {
    let (result, events) = capture(|| verify_receipt(delivery, receipt_verifier(key)).map(|_| ()));
    assert_eq!(result, Err(Error::Profile));
    let found = named(&events, "signature.rejected");
    assert_eq!(found.len(), 1, "{step}: {found:?}");
    assert_eq!(found[0]["level"], "WARN");
    assert_eq!(found[0]["step"], step);
    assert_eq!(found[0]["error_code"], "PROTO_PROFILE");
}

/// De cada JWS se comprueba la firma ES256 y nada más. Los esquemas ya
/// impiden que una entrega o un recibo traigan caducidad o audiencia; si se
/// relajaran, la biblioteca tampoco las juzgaría por su cuenta.
#[test]
fn signature_policy_checks_the_signature_and_no_registered_claim() {
    let policy = signature_policy();
    assert_eq!(policy.algorithms, [Algorithm::ES256]);
    assert!(policy.required_spec_claims.is_empty());
    assert!(!policy.validate_exp);
    assert!(!policy.validate_nbf);
    assert!(!policy.validate_aud);
}

#[test]
fn example_receipt_is_verified_as_it_is() {
    let (key, delivery) = example();
    assert!(verify_receipt(&delivery, receipt_verifier(&key)).is_ok());
}

#[test]
fn delivery_without_a_presentation_is_rejected() {
    let (key, mut delivery) = example();
    delivery.as_object_mut().unwrap().remove("presentation");
    assert_receipt_rejected(&key, &delivery, "presentation");
}

#[test]
fn presentation_that_is_not_an_sd_jwt_is_rejected() {
    let (key, delivery) = with_presentation(|_| String::new());
    assert_receipt_rejected(&key, &delivery, "presentation");
}

/// El perfil no usa vínculo de clave: una presentación que trae uno detrás de
/// sus revelaciones no se acepta, aunque el recibo y las revelaciones valgan.
#[test]
fn presentation_with_a_key_binding_is_rejected() {
    let (key, delivery) = with_presentation(|presentation| {
        let receipt = presentation.split('~').next().unwrap();
        format!("{presentation}{receipt}")
    });
    assert_receipt_rejected(&key, &delivery, "key_binding");
}

/// La verificación rechaza con un único aviso de ese paso.
fn assert_step_rejected(result: Result<(), Error>, events: &[Value], step: &str) {
    assert_rejected_at(result, events, step, Error::Profile);
}

/// La verificación rechaza con ese error y un único aviso de ese paso.
fn assert_rejected_at(result: Result<(), Error>, events: &[Value], step: &str, error: Error) {
    assert_eq!(result, Err(error), "{step}");
    let found = named(events, "signature.rejected");
    assert_eq!(found.len(), 1, "{step}: {found:?}");
    assert_eq!(found[0]["level"], "WARN");
    assert_eq!(found[0]["step"], step);
    assert_eq!(found[0]["error_code"], error.code());
}

/// El recibo declara la misma versión que la entrega que lo lleva. Aquí la
/// entrega no pasa por su firma: se cambia lo que declara y el recibo, que
/// sigue siendo válido, ya no concuerda.
#[test]
fn receipt_of_another_version_than_its_delivery_is_rejected() {
    let (key, mut delivery) = example();
    delivery["v"] = 2.into();
    let (result, events) =
        capture(|| verify_receipt(&delivery, receipt_verifier(&key)).map(|_| ()));
    assert_rejected_at(result, &events, "version", Error::Version);
}

/// Un sobre sin entrega, como el de una petición, no tiene nada que
/// verificar: quien llama ya lo aparta por su clase, y aquí tampoco pasa.
#[test]
fn envelope_without_a_delivery_is_rejected() {
    let (key, _) = example();
    let request = Envelope::read(REQUEST).unwrap();
    let (result, events) =
        capture(|| verify(&request, DeliveryKind::Grant, &key, Origin::External).map(|_| ()));
    assert_rejected_at(result, &events, "envelope", Error::Format);
}

/// Un JWS con el tipo que toca y un contenido que no es el documento que
/// dice ser se rechaza por su contenido, antes de mirar la firma.
#[test]
fn signed_content_that_is_not_its_document_is_rejected_by_its_payload() {
    use base64::{Engine, prelude::BASE64_URL_SAFE_NO_PAD};
    let (key, delivery) = example();
    let receipt = delivery["presentation"].as_str().unwrap();
    let receipt = receipt.split('~').next().unwrap();
    let parts: Vec<_> = receipt.split('.').collect();
    let empty = BASE64_URL_SAFE_NO_PAD.encode("{}");
    let compact = format!("{}.{empty}.{}", parts[0], parts[2]);
    let verifier = receipt_verifier(&key);
    let (result, events) = capture(|| verifier.check(&compact).map(|_| ()));
    assert_eq!(result, Err(Error::Format));
    let found = named(&events, "signature.rejected");
    assert_eq!(found.len(), 1);
    assert_eq!(found[0]["level"], "WARN");
    assert_eq!(found[0]["step"], "receipt_jws");
    assert_eq!(found[0]["reason"], "payload");
    assert_eq!(found[0]["error_code"], "PROTO_FORMAT");
}

/// Una clave sin alguna de sus coordenadas, o con una que no lo es, no sirve
/// para verificar nada. Tampoco la de un sobre inicial que no trajera clave,
/// que llega aquí como un valor nulo.
#[test]
fn key_without_usable_coordinates_is_rejected() {
    let (key, _) = example();
    let mut without_x = key.clone();
    without_x.as_object_mut().unwrap().remove("x");
    let mut without_y = key.clone();
    without_y.as_object_mut().unwrap().remove("y");
    let mut garbled = key;
    garbled["x"] = "no es base64".into();
    for key in [
        without_x,
        without_y,
        garbled,
        serde_json::json!({}),
        Value::Null,
    ] {
        let (result, events) = capture(|| decoding_key(&key, Origin::External).map(|_| ()));
        assert_step_rejected(result, &events, "key");
    }
}

#[test]
fn receipt_that_does_not_say_how_many_positions_it_has_is_rejected() {
    let (result, events) =
        capture(|| receipt_count(&serde_json::json!({}), Origin::External).map(|_| ()));
    assert_step_rejected(result, &events, "receipt_count");
}

/// Mensaje sintético de una posición revelada.
fn message() -> Value {
    serde_json::json!({"alias": "A", "text": "Texto ficticio"})
}

/// Una posición sin revelar es un objeto vacío y una revelada lleva un único
/// miembro con su propio nombre: cualquier otra forma se rechaza.
#[test]
fn receipt_position_with_another_shape_is_rejected() {
    for claims in [
        // Falta la segunda posición.
        serde_json::json!({"m001": {}}),
        // No es un objeto.
        serde_json::json!({"m001": {}, "m002": 7}),
        // Dos miembros en una posición.
        serde_json::json!({"m001": {}, "m002": {"m002": message(), "m003": message()}}),
        // El miembro lleva el nombre de otra posición.
        serde_json::json!({"m001": {}, "m002": {"m001": message()}}),
        // El miembro no es un mensaje.
        serde_json::json!({"m001": {}, "m002": {"m002": {"alias": "A"}}}),
    ] {
        let (result, events) =
            capture(|| disclosed_lines(&claims, 2, Origin::External).map(|_| ()));
        assert_step_rejected(result, &events, "disclosures");
    }
}

#[test]
fn receipt_positions_with_the_expected_shape_are_read_by_position() {
    let claims = serde_json::json!({"m001": {}, "m002": {"m002": message()}});
    let lines = disclosed_lines(&claims, 2, Origin::External).unwrap();
    assert_eq!(lines.keys().copied().collect::<Vec<_>>(), [2]);
    assert_eq!(lines[&2].text, "Texto ficticio");
}

/// La entrega declara exactamente lo que revela: ni falta la declaración,
/// ni nombra otras posiciones, ni trae revelaciones que no ha resuelto.
#[test]
fn declared_positions_that_are_not_exactly_the_revealed_ones_are_rejected() {
    let claims = serde_json::json!({"m001": {}, "m002": {"m002": message()}});
    let lines = disclosed_lines(&claims, 2, Origin::External).unwrap();
    for (delivery, disclosures) in [
        (serde_json::json!({}), 1),
        (serde_json::json!({"slots": [1]}), 1),
        (serde_json::json!({"slots": [1, 2]}), 1),
        (serde_json::json!({"slots": [2]}), 2),
    ] {
        let delivery = DeliveryClaims(&delivery);
        let (result, events) =
            capture(|| check_declared_slots(&delivery, &lines, disclosures, Origin::External));
        assert_step_rejected(result, &events, "slots");
    }
    let exact = serde_json::json!({"slots": [2]});
    assert_eq!(
        check_declared_slots(&DeliveryClaims(&exact), &lines, 1, Origin::External),
        Ok(())
    );
}

/// De un fallo de la biblioteca de firma solo sale un nombre fijo de su
/// clase: varias llevan texto ajeno.
#[test]
fn signature_failure_is_logged_as_a_fixed_class_name() {
    let (key, _) = example();
    for (kind, name) in [
        (ErrorKind::InvalidSignature, "invalid_signature"),
        (ErrorKind::InvalidToken, "invalid_token"),
        (ErrorKind::InvalidAlgorithm, "invalid_algorithm"),
        (ErrorKind::InvalidEcdsaKey, "invalid_key"),
        (ErrorKind::InvalidKeyFormat, "invalid_key"),
        (ErrorKind::ExpiredSignature, "other"),
        (ErrorKind::InvalidIssuer, "other"),
    ] {
        let verifier = receipt_verifier(&key);
        let (error, events) = capture(|| verifier.signature_rejected(&kind));
        assert_eq!(error, Error::Signature);
        let found = named(&events, "signature.rejected");
        assert_eq!(found.len(), 1, "{name}");
        assert_eq!(found[0]["step"], "receipt_jws");
        assert_eq!(found[0]["reason"], "signature");
        assert_eq!(found[0]["error_type"], name);
        assert_eq!(found[0]["error_code"], "PROTO_SIGNATURE");
    }
}

/// Lo que no es un JWS compacto no llega a comprobarse, ni cuando lo pide la
/// biblioteca de SD-JWT: su error no arrastra el texto recibido.
#[test]
fn text_that_is_not_a_compact_jws_is_rejected_before_any_signature_check() {
    let (key, _) = example();
    let verifier = receipt_verifier(&key);
    let (result, events) = capture(|| verifier.check("no-es-un-jws").map(|_| ()));
    assert_eq!(result, Err(Error::Format));
    let found = named(&events, "signature.rejected");
    assert_eq!(found.len(), 1);
    assert_eq!(found[0]["step"], "receipt_jws");
    assert_eq!(found[0]["reason"], "compact");
    let refused = verifier.verify_jwt("no-es-un-jws").unwrap_err();
    assert!(!refused.to_string().contains("no-es-un-jws"));
    assert_eq!(refused.to_string(), "Verification error: PROTO_FORMAT");
}
