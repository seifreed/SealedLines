use base64::{Engine, prelude::BASE64_URL_SAFE_NO_PAD};
use sealedlines_protocol::{
    DELIVERY_LIMIT, Document, Error, REQUEST_LIMIT, read_compact, read_document,
};

const INITIAL: &[u8] = include_bytes!("../../../examples/interop/01-inicial.slines");
const REQUEST: &[u8] = include_bytes!("../../../examples/interop/02-pedir-contexto.slines");

#[test]
fn v01_five_contracts_and_fixed_vectors() {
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
        }
    }
}

#[test]
fn v01_v13_reject_invalid_envelopes() {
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
    assert_eq!(
        read_document(
            Document::Envelope,
            request.replace("\"v\": 1", "\"v\": 2").as_bytes()
        ),
        Err(Error::Version)
    );
    let mut padded = REQUEST.to_vec();
    padded.resize(REQUEST_LIMIT, b' ');
    assert!(read_document(Document::Envelope, &padded).is_ok());
    padded.push(b' ');
    assert_eq!(
        read_document(Document::Envelope, &padded),
        Err(Error::Limit)
    );
    assert_eq!(
        read_document(Document::Envelope, &vec![b' '; DELIVERY_LIMIT + 1]),
        Err(Error::Limit)
    );
}

#[test]
fn v13_canonical_encoding_and_nested_fields() {
    let mut envelope: serde_json::Value = serde_json::from_slice(INITIAL).unwrap();
    envelope["key"]["d"] = "No debe admitirse material privado".into();
    assert!(read_document(Document::Envelope, &serde_json::to_vec(&envelope).unwrap()).is_err());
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
    let header = BASE64_URL_SAFE_NO_PAD.encode(r#"{"alg":"ES256","typ":"sealedlines+sd-jwt"}"#);
    assert!(read_compact(&format!("{header}.{payload}=.{signature}")).is_err());
}

#[test]
fn v12_receipt_positions_and_disclosure_byte_limits() {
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
