//! Contratos de lectura del formato sobre los ejemplos públicos de
//! interoperabilidad: esquemas, límites y reglas de cada documento.
use base64::{Engine, prelude::BASE64_URL_SAFE_NO_PAD};
use sealedlines_protocol::{
    DELIVERY_LIMIT, Error,
    test_support::{Document, REQUEST_LIMIT, read_compact, read_document},
};

const INITIAL: &[u8] = include_bytes!("../../../examples/interop/01-inicial.slines");
const REQUEST: &[u8] = include_bytes!("../../../examples/interop/02-pedir-contexto.slines");

#[test]
fn v01_five_contracts_and_fixed_vectors() {
    let mut deliveries = 0;
    for bytes in [
        INITIAL,
        REQUEST,
        include_bytes!("../../../examples/interop/03-ampliacion.slines"),
        include_bytes!("../../../examples/interop/04-pedir-privado.slines"),
        include_bytes!("../../../examples/interop/05-otro-recibo.slines"),
    ] {
        let envelope = read_document(Document::Envelope, bytes).unwrap();
        if let Some(delivery) = envelope.get("delivery") {
            let (header, bytes) = read_compact(delivery.as_str().unwrap()).unwrap();
            assert_eq!(header["typ"], "sealedlines-delivery+jwt");
            let delivery = read_document(Document::Delivery, &bytes).unwrap();
            let receipt = delivery["presentation"]
                .as_str()
                .unwrap()
                .split('~')
                .next()
                .unwrap();
            let (header, bytes) = read_compact(receipt).unwrap();
            assert_eq!(header["typ"], "sealedlines+sd-jwt");
            read_document(Document::Receipt, &bytes).unwrap();
            deliveries += 1;
        }
    }
    // Tres de los cinco llevan entrega; los otros dos son peticiones.
    assert_eq!(deliveries, 3);
}

#[test]
fn v13_request_with_mistyped_unknown_or_repeated_fields_is_rejected() {
    let request = String::from_utf8(REQUEST.to_vec()).unwrap();
    for (from, to) in [
        ("\"v\": 1", "\"v\": 1.0"),
        ("\"v\": 1", "\"v\": 1e0"),
        ("\"request\"", "\"unknown\""),
        ("\"slot\": 2", "\"slot\": 0"),
        ("\"slot\": 2", "\"slot\": 257"),
        ("\"slot\": 2", "\"slot\": \"2\""),
        ("\"slot\": 2", "\"slot\": 2, \"extra\": 1"),
        ("\"slot\": 2", "\"slot\": 2, \"slot\": 2"),
    ] {
        assert!(request.contains(from), "Mutación aplicada");
        assert!(read_document(Document::Envelope, request.replace(from, to).as_bytes()).is_err());
    }
}

#[test]
fn v01_request_of_another_version_is_a_version_error() {
    let request = String::from_utf8(REQUEST.to_vec()).unwrap();
    assert_eq!(
        read_document(
            Document::Envelope,
            request.replace("\"v\": 1", "\"v\": 2").as_bytes()
        ),
        Err(Error::Version)
    );
}

#[test]
fn v13_request_of_exactly_its_limit_is_read_and_one_more_byte_is_a_limit_error() {
    let mut padded = REQUEST.to_vec();
    padded.resize(REQUEST_LIMIT, b' ');
    assert!(read_document(Document::Envelope, &padded).is_ok());
    padded.push(b' ');
    assert_eq!(
        read_document(Document::Envelope, &padded),
        Err(Error::Limit)
    );
}

#[test]
fn v13_envelope_above_the_delivery_limit_is_a_limit_error() {
    assert_eq!(
        read_document(Document::Envelope, &vec![b' '; DELIVERY_LIMIT + 1]),
        Err(Error::Limit)
    );
}

#[test]
fn v13_envelope_with_private_key_material_is_rejected() {
    let mut envelope: serde_json::Value = serde_json::from_slice(INITIAL).unwrap();
    envelope["key"]["d"] = "No debe admitirse material privado".into();
    assert!(read_document(Document::Envelope, &serde_json::to_vec(&envelope).unwrap()).is_err());
}

#[test]
fn v13_header_with_repeated_unsigned_or_remote_key_fields_is_rejected() {
    let payload = BASE64_URL_SAFE_NO_PAD.encode(b"{}");
    let signature = BASE64_URL_SAFE_NO_PAD.encode([0; 64]);
    for header in [
        r#"{"alg":"ES256","alg":"ES256","typ":"sealedlines+sd-jwt"}"#,
        r#"{"alg":"none","typ":"sealedlines+sd-jwt"}"#,
        r#"{"alg":"ES256","typ":"sealedlines+sd-jwt","jku":"https://invalid.test"}"#,
    ] {
        let compact = format!(
            "{}.{payload}.{signature}",
            BASE64_URL_SAFE_NO_PAD.encode(header)
        );
        assert!(read_compact(&compact).is_err());
    }
}

#[test]
fn v13_compact_segment_with_base64_padding_is_rejected() {
    let payload = BASE64_URL_SAFE_NO_PAD.encode(b"{}");
    let signature = BASE64_URL_SAFE_NO_PAD.encode([0; 64]);
    let header = BASE64_URL_SAFE_NO_PAD.encode(r#"{"alg":"ES256","typ":"sealedlines+sd-jwt"}"#);
    assert!(read_compact(&format!("{header}.{payload}=.{signature}")).is_err());
}

#[test]
fn v12_receipt_whose_count_differs_from_its_positions_is_rejected() {
    let envelope = read_document(Document::Envelope, INITIAL).unwrap();
    let (_, bytes) = read_compact(envelope["delivery"].as_str().unwrap()).unwrap();
    let delivery = read_document(Document::Delivery, &bytes).unwrap();
    let (_, bytes) = read_compact(
        delivery["presentation"]
            .as_str()
            .unwrap()
            .split('~')
            .next()
            .unwrap(),
    )
    .unwrap();
    let mut receipt = read_document(Document::Receipt, &bytes).unwrap();
    receipt["n"] = 2.into();
    assert!(read_document(Document::Receipt, &serde_json::to_vec(&receipt).unwrap()).is_err());
}

#[test]
fn v12_disclosure_text_of_control_characters_or_blanks_is_rejected() {
    let salt = BASE64_URL_SAFE_NO_PAD.encode([0; 16]);
    for text in ["\r", "\0", " \t\n"] {
        let disclosure = serde_json::json!([salt, "m001", {"alias":"A", "text":text}]);
        assert!(
            read_document(
                Document::Disclosure,
                &serde_json::to_vec(&disclosure).unwrap()
            )
            .is_err()
        );
    }
}

#[test]
fn v12_disclosure_text_of_8192_bytes_is_read_and_two_more_are_a_limit_error() {
    let salt = BASE64_URL_SAFE_NO_PAD.encode([0; 16]);
    let mut disclosure = serde_json::json!([salt, "m001", {"alias":"A", "text":"é".repeat(4096)}]);
    assert!(
        read_document(
            Document::Disclosure,
            &serde_json::to_vec(&disclosure).unwrap()
        )
        .is_ok()
    );
    disclosure[2]["text"] = "é".repeat(4097).into();
    assert_eq!(
        read_document(
            Document::Disclosure,
            &serde_json::to_vec(&disclosure).unwrap()
        ),
        Err(Error::Limit)
    );
}
