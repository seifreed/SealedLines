//! Contratos de lectura del formato sobre los ejemplos públicos de
//! interoperabilidad: esquemas, límites y reglas de cada documento.
use base64::{Engine, prelude::BASE64_URL_SAFE_NO_PAD};
use sealedlines_protocol::{
    DELIVERY_LIMIT, Error,
    test_support::{Document, REQUEST_LIMIT, read_compact, read_document},
};

use sealedlines_diagnostics::testing::{capture, named};

const INITIAL: &[u8] = include_bytes!("../../../examples/interop/01-inicial.slines");
const REQUEST: &[u8] = include_bytes!("../../../examples/interop/02-pedir-contexto.slines");

/// Comprueba que una lectura se rechaza con ese error y por esa regla.
///
/// El error público dice la clase del rechazo (forma, versión, límite o
/// perfil), y varias reglas comparten clase. La regla que falló consta en el
/// único `document.rejected`: qué documento la aplicó (`kind`) y cuál fue
/// (`reason`), los dos nombres fijos. Es lo que distingue una regla de la de
/// al lado, y lo que afirma cada caso.
#[track_caller]
fn assert_rejected<T>(
    read: impl FnOnce() -> Result<T, Error>,
    error: Error,
    kind: &str,
    reason: &str,
    case: &str,
) {
    let (result, events) = capture(|| read().map(|_| ()));
    assert_eq!(result, Err(error), "{case}");
    let rejected = named(&events, "document.rejected");
    assert_eq!(rejected.len(), 1, "un único rechazo: {case}");
    for event in rejected {
        assert_eq!(event["kind"], kind, "{case}");
        assert_eq!(event["reason"], reason, "{case}");
    }
}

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
    // Un número que no es entero y una clave repetida no son JSON estricto;
    // lo demás es JSON, pero no el de una petición: lo dice su esquema.
    for (from, to, reason) in [
        ("\"v\": 1", "\"v\": 1.0", "value"),
        ("\"v\": 1", "\"v\": 1e0", "value"),
        // Una versión que no es un número no es «otra versión»: no es una
        // petición, y el rechazo es de forma.
        ("\"v\": 1", "\"v\": \"1\"", "schema"),
        ("\"v\": 1", "\"v\": \"2\"", "schema"),
        ("\"v\": 1", "\"v\": null", "schema"),
        ("\"v\": 1", "\"v\": -1", "schema"),
        ("\"request\"", "\"unknown\"", "schema"),
        ("\"slot\": 2", "\"slot\": 0", "schema"),
        ("\"slot\": 2", "\"slot\": 257", "schema"),
        ("\"slot\": 2", "\"slot\": \"2\"", "schema"),
        ("\"slot\": 2", "\"slot\": 2, \"extra\": 1", "schema"),
        ("\"slot\": 2", "\"slot\": 2, \"slot\": 2", "duplicate_key"),
    ] {
        assert!(request.contains(from), "Mutación aplicada");
        let changed = request.replace(from, to);
        let read = || read_document(Document::Envelope, changed.as_bytes());
        assert_rejected(read, Error::Format, "envelope", reason, to);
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
    let bytes = serde_json::to_vec(&envelope).unwrap();
    let read = || read_document(Document::Envelope, &bytes);
    assert_rejected(read, Error::Format, "envelope", "schema", "clave con `d`");
}

#[test]
fn v13_header_with_repeated_unsigned_or_remote_key_fields_is_rejected() {
    let payload = BASE64_URL_SAFE_NO_PAD.encode(b"{}");
    let signature = BASE64_URL_SAFE_NO_PAD.encode([0; 64]);
    for (header, reason) in [
        (
            r#"{"alg":"ES256","alg":"ES256","typ":"sealedlines+sd-jwt"}"#,
            "duplicate_key",
        ),
        (r#"{"alg":"none","typ":"sealedlines+sd-jwt"}"#, "schema"),
        (
            r#"{"alg":"ES256","typ":"sealedlines+sd-jwt","jku":"https://invalid.test"}"#,
            "schema",
        ),
    ] {
        let compact = format!(
            "{}.{payload}.{signature}",
            BASE64_URL_SAFE_NO_PAD.encode(header)
        );
        // Lo rechaza la cabecera, no el JWS que la lleva.
        let read = || read_compact(&compact);
        assert_rejected(read, Error::Format, "header", reason, header);
    }
}

#[test]
fn v13_compact_segment_with_base64_padding_is_rejected() {
    let payload = BASE64_URL_SAFE_NO_PAD.encode(b"{}");
    let signature = BASE64_URL_SAFE_NO_PAD.encode([0; 64]);
    let header = BASE64_URL_SAFE_NO_PAD.encode(r#"{"alg":"ES256","typ":"sealedlines+sd-jwt"}"#);
    let padded = format!("{header}.{payload}=.{signature}");
    let read = || read_compact(&padded);
    assert_rejected(read, Error::Format, "compact", "base64", "relleno");
    // Sin el relleno, el mismo JWS se lee.
    assert!(read_compact(&format!("{header}.{payload}.{signature}")).is_ok());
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
    let bytes = serde_json::to_vec(&receipt).unwrap();
    let read = || read_document(Document::Receipt, &bytes);
    assert_rejected(read, Error::Profile, "receipt", "claim_count", "n = 2");
}

#[test]
fn v12_disclosure_text_of_control_characters_or_blanks_is_rejected() {
    let salt = BASE64_URL_SAFE_NO_PAD.encode([0; 16]);
    for text in ["\r", "\0", " \t\n"] {
        let disclosure = serde_json::json!([salt, "m001", {"alias":"A", "text":text}]);
        let bytes = serde_json::to_vec(&disclosure).unwrap();
        let read = || read_document(Document::Disclosure, &bytes);
        assert_rejected(read, Error::Profile, "disclosure", "text", "texto ilegible");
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
