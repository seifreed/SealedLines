//! Formato v2: las versiones no se mezclan y un tamaño que no es un cubo no se admite.
use super::*;

/// Firma de nuevo un contenido con la clave de la fuente.
fn resign(source: &SourceCase, typ: &str, payload: &Value) -> String {
    source
        .signer
        .sign_jwt(&json!({"typ":typ}), payload)
        .unwrap()
}

/// La entrega se rechaza por su versión con un único aviso de ese paso.
fn assert_version_rejected(bytes: &[u8]) {
    let (result, events) = capture(|| verify_initial(bytes).map(|_| ()));
    assert_eq!(result, Err(Error::Version));
    let found = named(&events, "signature.rejected");
    assert_eq!(found.len(), 1);
    assert_eq!(found[0]["level"], "WARN");
    assert_eq!(found[0]["step"], "version");
    assert_eq!(found[0]["error_code"], "PROTO_VERSION");
}

/// Una fuente de cada versión con la versión que no es la suya.
fn sources_with_the_other_version() -> [(SourceCase, u16); 2] {
    [(source(3), 2), (source_v2(3, 0), 1)]
}

#[test]
fn v2_envelope_declaring_another_version_than_its_delivery_is_rejected() {
    for (source, other) in sources_with_the_other_version() {
        let initial = source.delivery(&[3], None).unwrap();
        // El sobre declara otra versión que la entrega firmada.
        let mut envelope: Value = serde_json::from_slice(&initial).unwrap();
        envelope["v"] = other.into();
        assert_version_rejected(&serde_json::to_vec(&envelope).unwrap());
    }
}

#[test]
fn v2_delivery_declaring_another_version_than_its_receipt_is_rejected() {
    for (source, other) in sources_with_the_other_version() {
        let source = &source;
        let initial = source.delivery(&[3], None).unwrap();
        // La entrega firmada declara otra versión que su recibo.
        let (mut delivery, _) = signed(&initial);
        delivery["v"] = other.into();
        let outer = resign(source, "sealedlines-delivery+jwt", &delivery);
        let bytes = serde_json::to_vec(
            &json!({"v":other,"kind":"initial","key":source.key.jwk(),"delivery":outer}),
        )
        .unwrap();
        assert_version_rejected(&bytes);
    }
}

#[test]
fn v2_receipt_whose_size_is_not_a_bucket_is_rejected_with_valid_signatures() {
    // Un recibo v2 cuyo tamaño no es un cubo no tiene la forma del formato,
    // aunque todas las firmas sean válidas.
    let v1 = source(3);
    let initial = v1.delivery(&[3], None).unwrap();
    let (mut delivery, mut receipt) = signed(&initial);
    receipt["v"] = 2.into();
    let presentation = delivery["presentation"].as_str().unwrap().to_owned();
    let (_, disclosures) = presentation.split_once('~').unwrap();
    let receipt = resign(&v1, "sealedlines+sd-jwt", &receipt);
    delivery["v"] = 2.into();
    delivery["receiptId"] = Sha256Hasher.hash_b64(receipt.as_bytes()).into();
    delivery["presentation"] = format!("{receipt}~{disclosures}").into();
    let outer = resign(&v1, "sealedlines-delivery+jwt", &delivery);
    let bytes =
        serde_json::to_vec(&json!({"v":2,"kind":"initial","key":v1.key.jwk(),"delivery":outer}))
            .unwrap();
    assert!(matches!(verify_initial(&bytes), Err(Error::Format)));
}

#[test]
fn v2_request_has_no_version_two_and_future_versions_stay_out() {
    let initial = source(3).delivery(&[3], None).unwrap();
    // La petición no tiene versión 2 y las versiones futuras siguen fuera.
    for (kind, version) in [("request", 2), ("initial", 3), ("grant", 3)] {
        let mut envelope: Value = serde_json::from_slice(&initial).unwrap();
        envelope["v"] = version.into();
        envelope["kind"] = kind.into();
        assert_eq!(
            read_document(Document::Envelope, &serde_json::to_vec(&envelope).unwrap()),
            Err(Error::Version)
        );
    }
}

#[test]
fn initial_delivery_of_a_v2_receipt_is_not_incorporated_into_a_v1_case() {
    let initial = source(3).delivery(&[3], None).unwrap();
    let v2 = source_v2(3, 0);
    // Es otro recibo: un expediente no cambia de recibo ni de versión.
    let mut viewer = ViewerCase::open(verify_initial(&initial).unwrap());
    let other = v2.delivery(&[3], None).unwrap();
    assert_eq!(viewer.incorporate(&other), Err(Error::ReceiptConflict));
}
