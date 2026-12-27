//! Formato v2: las versiones no se mezclan y un tamaño que no es un cubo no se admite.
use super::*;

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

/// Una fuente de cada versión, con su entrega inicial del tercer mensaje ya
/// emitida, y la versión que no es la suya.
fn sources_with_the_other_version() -> [(SourceCase, Vec<u8>, u16); 2] {
    [(source(3), 2), (source_v2(3, 0), 1)].map(|(mut source, other)| {
        let third = source.position_of(3);
        let initial = issue_initial(&mut source, &[third]);
        (source, initial, other)
    })
}

#[test]
fn v2_envelope_declaring_another_version_than_its_delivery_is_rejected() {
    for (_, initial, other) in sources_with_the_other_version() {
        // El sobre declara otra versión que la entrega firmada.
        let mut envelope: Value = serde_json::from_slice(&initial).unwrap();
        envelope["v"] = other.into();
        assert_version_rejected(&serde_json::to_vec(&envelope).unwrap());
    }
}

#[test]
fn v2_delivery_declaring_another_version_than_its_receipt_is_rejected() {
    for (source, initial, other) in sources_with_the_other_version() {
        let source = &source;
        // La entrega firmada declara otra versión que su recibo.
        let (mut delivery, _) = signed(&initial);
        delivery["v"] = other.into();
        let outer = sign_as(source, "sealedlines-delivery+jwt", &delivery);
        let bytes = serde_json::to_vec(
            &json!({"v":other,"kind":"initial","key":key_of(&initial),"delivery":outer}),
        )
        .unwrap();
        assert_version_rejected(&bytes);
    }
}

#[test]
fn v2_receipt_whose_size_is_not_a_bucket_is_rejected_with_valid_signatures() {
    // Un recibo v2 cuyo tamaño no es un cubo no tiene la forma del formato,
    // aunque todas las firmas sean válidas.
    let (v1, _, initial) = delivered(3, &[3]);
    let (mut delivery, mut receipt) = signed(&initial);
    receipt["v"] = 2.into();
    let presentation = delivery["presentation"].as_str().unwrap().to_owned();
    let (_, disclosures) = presentation.split_once('~').unwrap();
    let receipt = sign_as(&v1, "sealedlines+sd-jwt", &receipt);
    delivery["v"] = 2.into();
    delivery["receiptId"] = Sha256Hasher.hash_b64(receipt.as_bytes()).into();
    delivery["presentation"] = format!("{receipt}~{disclosures}").into();
    let outer = sign_as(&v1, "sealedlines-delivery+jwt", &delivery);
    let key = key_of(&initial);
    let bytes =
        serde_json::to_vec(&json!({"v":2,"kind":"initial","key":key,"delivery":outer})).unwrap();
    // Lo dice la lectura del recibo: con tres posiciones no cumple el
    // esquema de la versión 2.
    let (result, events) = capture(|| verify_initial(&bytes).map(|_| ()));
    assert_eq!(result, Err(Error::Format));
    let rejected = named(&events, "signature.rejected");
    assert_eq!(rejected.len(), 1);
    assert_eq!(rejected[0]["step"], "receipt_jws");
    assert_eq!(rejected[0]["reason"], "payload");
    let unread: Vec<_> = named(&events, "document.rejected")
        .into_iter()
        .filter(|event| event["kind"] == "receipt")
        .collect();
    assert_eq!(unread.len(), 1);
    assert_eq!(unread[0]["reason"], "schema");
}

#[test]
fn v2_request_has_no_version_two_and_future_versions_stay_out() {
    let (_, _, initial) = delivered(3, &[3]);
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

/// La entrega inicial de un expediente de la otra versión es, para el que ya
/// existe, la de otro recibo: se rechaza por eso, no por su versión, que el
/// expediente no mira. Lo que sí es de este recibo y declara otra versión lo
/// rechaza la verificación (`viewer::tests::forged`).
#[test]
fn initial_delivery_of_a_case_of_the_other_version_is_another_receipt() {
    let (_, mut viewer, _) = delivered(3, &[3]);
    let mut v2 = source_v2(3, 0);
    let third = v2.position_of(3);
    let other = issue_initial(&mut v2, &[third]);
    assert_eq!(verify_initial(&other).unwrap().format_version(), 2);
    let (result, events) = capture(|| viewer.incorporate(&other));
    assert_eq!(result, Err(Error::ReceiptConflict));
    let rejected = named(&events, "delivery.rejected");
    assert_eq!(rejected.len(), 1);
    assert_eq!(rejected[0]["reason"], "receipt");
    assert!(named(&events, "signature.rejected").is_empty());
}
