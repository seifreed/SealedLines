//! Lo firmado y lo declarado deben concordar: rechazos de perfil y defectos propios.
use super::*;

/// Las revelaciones de una entrega van por orden de posición, las guarde
/// el expediente en el orden que las guarde. No hay vía pública para llegar
/// aquí: una entrega de varias posiciones solo es la inicial, y un expediente
/// con las revelaciones en otro orden solo sale de una restauración, que ya
/// tiene su inicial. Por eso la prueba desordena el campo y firma por dentro.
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
    let (source, _, initial) = delivered(3, &[3]);
    let mut envelope: Value = serde_json::from_slice(&initial).unwrap();
    let (_, payload) = read_compact(envelope["delivery"].as_str().unwrap()).unwrap();
    let mut payload: Value = serde_json::from_slice(&payload).unwrap();
    payload["slots"] = json!([2]);
    envelope["delivery"] = sign_as(&source, "sealedlines-delivery+jwt", &payload).into();
    let bytes = serde_json::to_vec(&envelope).unwrap();
    assert_receipt_rejected(&bytes, "slots", Error::Profile);
}

/// Entrega inicial con todas sus firmas válidas cuyo recibo se alteró antes
/// de firmarlo: solo el perfil del recibo puede rechazarla.
fn initial_with_receipt(edit: impl Fn(&mut Value)) -> Vec<u8> {
    let (source, _, initial) = delivered(3, &[3]);
    let envelope: Value = serde_json::from_slice(&initial).unwrap();
    let (_, payload) = read_compact(envelope["delivery"].as_str().unwrap()).unwrap();
    let mut delivery: Value = serde_json::from_slice(&payload).unwrap();
    let presentation = delivery["presentation"].as_str().unwrap().to_owned();
    let (receipt_jws, disclosures) = presentation.split_once('~').unwrap();
    let (_, bytes) = read_compact(receipt_jws).unwrap();
    let mut receipt: Value = serde_json::from_slice(&bytes).unwrap();
    edit(&mut receipt);
    let receipt = sign_as(&source, "sealedlines+sd-jwt", &receipt);
    delivery["receiptId"] = Sha256Hasher.hash_b64(receipt.as_bytes()).into();
    delivery["presentation"] = format!("{receipt}~{disclosures}").into();
    let outer = sign_as(&source, "sealedlines-delivery+jwt", &delivery);
    serde_json::to_vec(&json!({"v":1,"kind":"initial","key":key_of(&initial),"delivery":outer}))
        .unwrap()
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
    assert_eq!(rejected[0]["error_code"], error.code());
}

/// La verificación rechaza la entrega por el contenido de su recibo, y la
/// lectura del recibo dice una vez cuál de sus reglas no cumple.
fn assert_receipt_unreadable(bytes: &[u8], error: Error, rule: &str) {
    let (result, events) = capture(|| verify_initial(bytes).map(|_| ()));
    assert_eq!(result, Err(error), "{rule}");
    let rejected = named(&events, "signature.rejected");
    assert_eq!(rejected.len(), 1, "{rule}");
    assert_eq!(rejected[0]["step"], "receipt_jws");
    assert_eq!(rejected[0]["reason"], "payload");
    let unread: Vec<_> = named(&events, "document.rejected")
        .into_iter()
        .filter(|event| event["kind"] == "receipt")
        .collect();
    assert_eq!(unread.len(), 1, "{rule}");
    assert_eq!(unread[0]["reason"], rule);
    assert_eq!(unread[0]["error_code"], error.code());
}

/// El recibo sin alterar, firmado de nuevo por el mismo camino, se verifica:
/// lo que rechaza a los demás es lo que cada prueba cambia.
#[test]
fn v12_receipt_signed_again_without_changes_is_verified() {
    let verified = verify_initial(&initial_with_receipt(|_| {})).unwrap();
    assert_eq!(verified.positions(), [3]);
}

/// El recibo tiene exactamente las posiciones que declara: ni una menos ni
/// una más. Es una sola regla, la del recuento, por sus dos lados.
#[test]
fn v12_receipt_whose_positions_are_not_exactly_its_count_is_rejected() {
    let missing = initial_with_receipt(|receipt| {
        receipt.as_object_mut().unwrap().remove("m002");
    });
    let beyond = initial_with_receipt(|receipt| {
        receipt["m004"] = receipt["m003"].clone();
    });
    for bytes in [missing, beyond] {
        assert_receipt_unreadable(&bytes, Error::Profile, "claim_count");
    }
}

/// Dos posiciones no comparten resumen: es otra regla, la del resumen, y el
/// recuento se cumple.
#[test]
fn v12_receipt_with_a_repeated_position_is_rejected() {
    let bytes = initial_with_receipt(|receipt| {
        receipt["m002"] = receipt["m001"].clone();
    });
    assert_receipt_unreadable(&bytes, Error::Profile, "digest");
}

#[test]
fn v12_receipt_with_a_count_above_the_maximum_is_rejected() {
    let bytes = initial_with_receipt(|receipt| {
        receipt["n"] = json!(257);
    });
    assert_receipt_unreadable(&bytes, Error::Format, "schema");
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
