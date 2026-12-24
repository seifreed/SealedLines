//! Defensa en profundidad de la presentación del recibo. El esquema de la
//! entrega ya rechaza estas formas antes de llegar aquí (la presentación
//! termina en `~` y solo lleva revelaciones), así que se comprueban
//! directamente: si el esquema se relajara, el verificador las seguiría
//! rechazando.
use super::*;
use sealedlines_diagnostics::testing::{capture, named};

const INITIAL: &[u8] = include_bytes!("../../../../../examples/interop/01-inicial.slines");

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
