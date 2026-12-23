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

#[test]
fn v2_three_contracts_and_fixed_vectors() {
    let expected: serde_json::Value =
        serde_json::from_slice(include_bytes!("../../../examples/interop-v2/esperado.json"))
            .unwrap();
    for bytes in [
        include_bytes!("../../../examples/interop-v2/01-inicial.slines").as_slice(),
        include_bytes!("../../../examples/interop-v2/03-ampliacion.slines"),
    ] {
        let envelope = read_document(Document::Envelope, bytes).unwrap();
        assert_eq!(envelope["v"], 2);
        let (header, bytes) = read_compact(envelope["delivery"].as_str().unwrap()).unwrap();
        assert_eq!(header["typ"], "sealedlines-delivery+jwt");
        let delivery = read_document(Document::Delivery, &bytes).unwrap();
        assert_eq!(delivery["v"], 2);
        assert_eq!(delivery["receiptId"], expected["receiptId"]);
        let receipt = delivery["presentation"]
            .as_str()
            .unwrap()
            .split('~')
            .next()
            .unwrap();
        let (header, bytes) = read_compact(receipt).unwrap();
        assert_eq!(header["typ"], "sealedlines+sd-jwt");
        let receipt = read_document(Document::Receipt, &bytes).unwrap();
        assert_eq!(receipt["v"], 2);
        assert_eq!(receipt["n"], expected["positions"]);
        assert_eq!(receipt.as_object().unwrap().len(), 16 + 4);
    }
    // Las peticiones son el mismo documento v1, también sobre relleno.
    for (bytes, slot) in [
        (
            include_bytes!("../../../examples/interop-v2/02-pedir-contexto.slines").as_slice(),
            &expected["afterGrantVisible"][0],
        ),
        (
            include_bytes!("../../../examples/interop-v2/04-pedir-relleno.slines"),
            &expected["fillerRequested"],
        ),
    ] {
        let request = read_document(Document::Envelope, bytes).unwrap();
        assert_eq!(request["v"], 1);
        assert_eq!(request["kind"], "request");
        assert_eq!(request["receiptId"], expected["receiptId"]);
        assert_eq!(&request["slot"], slot);
    }
}

#[test]
fn v2_receipt_profile_and_version_boundaries() {
    let receipt = |version: u64, n: u64, slots: u64| {
        let mut value = serde_json::json!({"v":version,"n":n,"_sd_alg":"sha-256",
            "iss":"urn:uuid:00000000-0000-4000-8000-000000000000"});
        for slot in 1..=slots {
            let mut bytes = [7; 32];
            // Byte bajo de la posición: basta para que los resúmenes difieran.
            bytes[0] = slot.to_le_bytes()[0];
            value[format!("m{slot:03}")] =
                serde_json::json!({"_sd":[BASE64_URL_SAFE_NO_PAD.encode(bytes)]});
        }
        serde_json::to_vec(&value).unwrap()
    };
    for bucket in [16, 32, 64, 128, 256] {
        assert!(read_document(Document::Receipt, &receipt(2, bucket, bucket)).is_ok());
    }
    // El tamaño real no es un valor admitido: solo los cubos.
    for n in [1, 3, 15, 17, 100, 255] {
        assert_eq!(
            read_document(Document::Receipt, &receipt(2, n, n)),
            Err(Error::Format),
            "{n}"
        );
    }
    // Todas las posiciones del cubo están presentes.
    assert_eq!(
        read_document(Document::Receipt, &receipt(2, 32, 16)),
        Err(Error::Profile)
    );
    // La v1 no cambia y las versiones desconocidas siguen fuera.
    assert!(read_document(Document::Receipt, &receipt(1, 3, 3)).is_ok());
    assert_eq!(
        read_document(Document::Receipt, &receipt(3, 16, 16)),
        Err(Error::Version)
    );
    let initial = include_bytes!("../../../examples/interop-v2/01-inicial.slines");
    let mut envelope: serde_json::Value = serde_json::from_slice(initial).unwrap();
    envelope["v"] = 3.into();
    assert_eq!(
        read_document(Document::Envelope, &serde_json::to_vec(&envelope).unwrap()),
        Err(Error::Version)
    );
    envelope["v"] = 2.into();
    envelope["extra"] = 1.into();
    assert_eq!(
        read_document(Document::Envelope, &serde_json::to_vec(&envelope).unwrap()),
        Err(Error::Format)
    );
}
