//! Lo firmado y lo declarado deben concordar: rechazos de perfil y defectos propios.
use super::*;

#[test]
fn v09_signed_selection_mismatch_rejected_without_state_change() {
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

#[test]
fn v12_signed_receipt_profile_errors() {
    let source = source(3);
    let initial = source.delivery(&[3], None).unwrap();
    let envelope: Value = serde_json::from_slice(&initial).unwrap();
    let (_, payload) = read_compact(envelope["delivery"].as_str().unwrap()).unwrap();
    let delivery: Value = serde_json::from_slice(&payload).unwrap();
    let presentation = delivery["presentation"].as_str().unwrap();
    let (receipt_jws, disclosures) = presentation.split_once('~').unwrap();
    let (_, bytes) = read_compact(receipt_jws).unwrap();
    let receipt: Value = serde_json::from_slice(&bytes).unwrap();
    for variant in 0..5 {
        let mut receipt = receipt.clone();
        match variant {
            0 => {
                receipt.as_object_mut().unwrap().remove("m002");
            }
            1 => {
                receipt["m002"] = receipt["m001"].clone();
            }
            2 => {
                receipt["m004"] = receipt["m003"].clone();
            }
            3 => {
                receipt["n"] = json!(257);
            }
            _ => {
                // La revelación de m003 no puede ocupar una casilla de nombre distinto.
                let third = receipt["m003"].clone();
                receipt["m003"] = receipt["m002"].clone();
                receipt["m002"] = third;
            }
        }
        let receipt = source
            .signer
            .sign_jwt(&json!({"typ":"sealedlines+sd-jwt"}), &receipt)
            .unwrap();
        let mut delivery = delivery.clone();
        delivery["receiptId"] = Sha256Hasher.hash_b64(receipt.as_bytes()).into();
        delivery["presentation"] = format!("{receipt}~{disclosures}").into();
        let outer = source
            .signer
            .sign_jwt(&json!({"typ":"sealedlines-delivery+jwt"}), &delivery)
            .unwrap();
        let bytes =
            serde_json::to_vec(&json!({"v":1,"kind":"initial","key":source.key,"delivery":outer}))
                .unwrap();
        assert!(verify_initial(&bytes).is_err());
    }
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
