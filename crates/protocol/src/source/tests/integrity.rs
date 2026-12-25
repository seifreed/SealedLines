//! Lo firmado y lo declarado deben concordar: rechazos de perfil y defectos propios.
use super::*;

/// Las revelaciones de una entrega van por orden de posición, las guarde
/// el expediente en el orden que las guarde.
#[test]
fn delivery_discloses_by_position_whatever_the_stored_order() {
    let mut source = source(3);
    source.full.disclosures.reverse();
    let bytes = source.delivery(&[1, 2, 3], None).unwrap();
    let (delivery, _) = signed(&bytes);
    let names: Vec<String> = delivery["presentation"]
        .as_str()
        .unwrap()
        .split('~')
        .skip(1)
        .filter(|disclosure| !disclosure.is_empty())
        .map(|disclosure| {
            let bytes = BASE64_URL_SAFE_NO_PAD.decode(disclosure).unwrap();
            let disclosure: Value = serde_json::from_slice(&bytes).unwrap();
            disclosure[1].as_str().unwrap().to_owned()
        })
        .collect();
    assert_eq!(names, [1, 2, 3].map(crate::format::claim_name));
    assert_eq!(verify_initial(&bytes).unwrap().positions(), [1, 2, 3]);
}

#[test]
fn v09_signed_selection_mismatch_is_rejected() {
    let source = source(3);
    let initial = source.delivery(&[3], None).unwrap();
    let mut envelope: Value = serde_json::from_slice(&initial).unwrap();
    let (_, payload) = read_compact(envelope["delivery"].as_str().unwrap()).unwrap();
    let mut payload: Value = serde_json::from_slice(&payload).unwrap();
    payload["slots"] = json!([2]);
    envelope["delivery"] = source
        .signer
        .sign_jwt(&json!({"typ":"sealedlines-delivery+jwt"}), &payload)
        .unwrap()
        .into();
    assert!(matches!(
        verify_initial(&serde_json::to_vec(&envelope).unwrap()),
        Err(Error::Profile)
    ));
}

/// Entrega inicial con todas sus firmas válidas cuyo recibo se alteró antes
/// de firmarlo: solo el perfil del recibo puede rechazarla.
fn initial_with_receipt(edit: impl Fn(&mut Value)) -> Vec<u8> {
    let source = source(3);
    let initial = source.delivery(&[3], None).unwrap();
    let envelope: Value = serde_json::from_slice(&initial).unwrap();
    let (_, payload) = read_compact(envelope["delivery"].as_str().unwrap()).unwrap();
    let mut delivery: Value = serde_json::from_slice(&payload).unwrap();
    let presentation = delivery["presentation"].as_str().unwrap().to_owned();
    let (receipt_jws, disclosures) = presentation.split_once('~').unwrap();
    let (_, bytes) = read_compact(receipt_jws).unwrap();
    let mut receipt: Value = serde_json::from_slice(&bytes).unwrap();
    edit(&mut receipt);
    let receipt = source
        .signer
        .sign_jwt(&json!({"typ":"sealedlines+sd-jwt"}), &receipt)
        .unwrap();
    delivery["receiptId"] = Sha256Hasher.hash_b64(receipt.as_bytes()).into();
    delivery["presentation"] = format!("{receipt}~{disclosures}").into();
    let outer = source
        .signer
        .sign_jwt(&json!({"typ":"sealedlines-delivery+jwt"}), &delivery)
        .unwrap();
    serde_json::to_vec(&json!({"v":1,"kind":"initial","key":source.key,"delivery":outer})).unwrap()
}

/// La verificación rechaza la entrega en ese paso, con ese error y un
/// único aviso.
fn assert_receipt_rejected(bytes: &[u8], step: &str, error: Error) {
    let (result, events) = capture(|| verify_initial(bytes).map(|_| ()));
    assert_eq!(result, Err(error), "{step}");
    let rejected = named(&events, "signature.rejected");
    assert_eq!(rejected.len(), 1, "{step}");
    assert_eq!(rejected[0]["level"], "WARN");
    assert_eq!(rejected[0]["step"], step);
}

/// El recibo sin alterar, firmado de nuevo por el mismo camino, se verifica:
/// lo que rechaza a los demás es lo que cada prueba cambia.
#[test]
fn v12_receipt_signed_again_without_changes_is_verified() {
    assert!(verify_initial(&initial_with_receipt(|_| {})).is_ok());
}

#[test]
fn v12_receipt_with_a_missing_position_is_rejected() {
    let bytes = initial_with_receipt(|receipt| {
        receipt.as_object_mut().unwrap().remove("m002");
    });
    assert_receipt_rejected(&bytes, "receipt_jws", Error::Profile);
}

#[test]
fn v12_receipt_with_a_repeated_position_is_rejected() {
    let bytes = initial_with_receipt(|receipt| {
        receipt["m002"] = receipt["m001"].clone();
    });
    assert_receipt_rejected(&bytes, "receipt_jws", Error::Profile);
}

#[test]
fn v12_receipt_with_a_position_beyond_its_count_is_rejected() {
    let bytes = initial_with_receipt(|receipt| {
        receipt["m004"] = receipt["m003"].clone();
    });
    assert_receipt_rejected(&bytes, "receipt_jws", Error::Profile);
}

#[test]
fn v12_receipt_with_a_count_above_the_maximum_is_rejected() {
    let bytes = initial_with_receipt(|receipt| {
        receipt["n"] = json!(257);
    });
    assert_receipt_rejected(&bytes, "receipt_jws", Error::Format);
}

#[test]
fn v12_disclosure_in_a_slot_of_another_name_is_rejected() {
    let bytes = initial_with_receipt(|receipt| {
        // La revelación de m003 no puede ocupar una casilla de nombre distinto.
        let third = receipt["m003"].clone();
        receipt["m003"] = receipt["m002"].clone();
        receipt["m002"] = third;
    });
    assert_receipt_rejected(&bytes, "disclosures", Error::Profile);
}

/// La comprobación propia de una emisión recién firmada solo puede fallar por
/// un defecto del programa: nunca se presenta como un rechazo de lo escrito.
#[test]
fn issuance_self_check_failure_is_an_internal_defect() {
    for cause in [Error::Profile, Error::Signature, Error::Format] {
        let (error, events) = capture(|| crate::source::issue::self_check_failed("compare", cause));
        assert_eq!(error, Error::Internal);
        let failed = named(&events, "issuance.self_check_failed");
        assert_eq!(failed.len(), 1);
        assert_eq!(failed[0]["level"], "ERROR");
        assert_eq!(failed[0]["error_code"], "PROTO_INTERNAL");
        assert_eq!(failed[0]["error_type"], cause.code());
        assert_eq!(failed[0]["step"], "compare");
    }
}
