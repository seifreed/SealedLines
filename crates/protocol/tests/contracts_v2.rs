//! Contratos de lectura del formato v2 sobre sus ejemplos públicos: los
//! tres documentos, los cubos del recibo y los límites entre versiones.
use base64::{Engine, prelude::BASE64_URL_SAFE_NO_PAD};
use sealedlines_protocol::{
    Error,
    test_support::{Document, read_compact, read_document},
};

/// Lo que los vectores fijos deben dar. Si no se pudiera leer, el valor
/// nulo hace fallar cada comparación.
fn expected() -> serde_json::Value {
    serde_json::from_slice(include_bytes!("../../../examples/interop-v2/esperado.json"))
        .unwrap_or_default()
}

#[test]
fn v2_deliveries_of_the_fixed_vectors_follow_the_three_contracts() {
    let expected = expected();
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
}

#[test]
fn v2_requests_are_the_same_v1_document_even_over_filler() {
    let expected = expected();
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

/// Recibo sintético de la versión dada que declara `n` posiciones y trae
/// `slots`. Si no se pudiera serializar, los bytes vacíos no se leen como
/// recibo y la prueba falla.
fn receipt(version: u64, n: u64, slots: u64) -> Vec<u8> {
    let mut value = serde_json::Map::new();
    value.insert("v".into(), version.into());
    value.insert("n".into(), n.into());
    value.insert("_sd_alg".into(), "sha-256".into());
    value.insert(
        "iss".into(),
        "urn:uuid:00000000-0000-4000-8000-000000000000".into(),
    );
    for slot in 1..=slots {
        let mut bytes = [7; 32];
        // Byte bajo de la posición: basta para que los resúmenes difieran.
        bytes[0] = slot.to_le_bytes()[0];
        value.insert(
            format!("m{slot:03}"),
            serde_json::json!({"_sd":[BASE64_URL_SAFE_NO_PAD.encode(bytes)]}),
        );
    }
    serde_json::to_vec(&value).unwrap_or_default()
}

#[test]
fn v2_receipt_of_every_bucket_is_read() {
    for bucket in [16, 32, 64, 128, 256] {
        assert!(read_document(Document::Receipt, &receipt(2, bucket, bucket)).is_ok());
    }
}

#[test]
fn v2_receipt_of_a_size_that_is_not_a_bucket_is_a_format_error() {
    // El tamaño real no es un valor admitido: solo los cubos.
    for n in [1, 3, 15, 17, 100, 255] {
        assert_eq!(
            read_document(Document::Receipt, &receipt(2, n, n)),
            Err(Error::Format),
            "{n}"
        );
    }
}

#[test]
fn v2_receipt_missing_positions_of_its_bucket_is_a_profile_error() {
    // Todas las posiciones del cubo están presentes.
    assert_eq!(
        read_document(Document::Receipt, &receipt(2, 32, 16)),
        Err(Error::Profile)
    );
}

#[test]
fn v1_receipt_of_its_real_size_is_still_read() {
    // La v1 no cambia y las versiones desconocidas siguen fuera.
    assert!(read_document(Document::Receipt, &receipt(1, 3, 3)).is_ok());
}

#[test]
fn receipt_of_an_unknown_version_is_a_version_error() {
    assert_eq!(
        read_document(Document::Receipt, &receipt(3, 16, 16)),
        Err(Error::Version)
    );
}

#[test]
fn envelope_of_an_unknown_version_is_a_version_error() {
    let initial = include_bytes!("../../../examples/interop-v2/01-inicial.slines");
    let mut envelope: serde_json::Value = serde_json::from_slice(initial).unwrap();
    envelope["v"] = 3.into();
    assert_eq!(
        read_document(Document::Envelope, &serde_json::to_vec(&envelope).unwrap()),
        Err(Error::Version)
    );
}

#[test]
fn v2_envelope_with_an_unknown_field_is_a_format_error() {
    let initial = include_bytes!("../../../examples/interop-v2/01-inicial.slines");
    let mut envelope: serde_json::Value = serde_json::from_slice(initial).unwrap();
    envelope["v"] = 2.into();
    envelope["extra"] = 1.into();
    assert_eq!(
        read_document(Document::Envelope, &serde_json::to_vec(&envelope).unwrap()),
        Err(Error::Format)
    );
}
