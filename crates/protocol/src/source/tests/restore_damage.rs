//! Restaurar un expediente de emisión cuya instantánea está dañada: la
//! revisión, la clave, la emisión completa, la entrega inicial, una
//! ampliación ilegible y el historial. Cada daño es un fallo de integridad
//! con su paso. Las ampliaciones que no concuerdan con el recibo están en
//! `restore_rejections`.
use super::restore_rejections::{assert_restore_fails, damaged, granted_source};
use super::*;

/// Sal sintética de una revelación escrita a mano: dieciséis bytes a cero.
const SALT: &str = "AAAAAAAAAAAAAAAAAAAAAA";

/// Revelación escrita a mano de la declaración `name` con ese texto.
pub(super) fn disclosure(name: &str, text: &str) -> String {
    let content = json!([SALT, name, {"alias": "A", "text": text}]);
    BASE64_URL_SAFE_NO_PAD.encode(serde_json::to_vec(&content).unwrap())
}

/// Nombre de la declaración que guarda una revelación.
fn claim_of(disclosure: &str) -> String {
    let decoded = BASE64_URL_SAFE_NO_PAD.decode(disclosure).unwrap();
    let content: Value = serde_json::from_slice(&decoded).unwrap();
    content[1].as_str().unwrap().to_owned()
}

/// Instantánea de `source` con las revelaciones de su emisión completa
/// cambiadas por `edit`; el recibo firmado queda como estaba.
fn with_disclosures(source: &SourceCase, edit: impl Fn(&mut Vec<String>)) -> Vec<u8> {
    damaged(source, |snapshot| {
        edit_issuance(snapshot, |_, disclosures| edit(disclosures));
    })
}

/// Cambia, en una instantánea, el recibo y las revelaciones de su emisión
/// completa.
pub(super) fn edit_issuance(snapshot: &mut Value, edit: impl Fn(&mut String, &mut Vec<String>)) {
    let full = snapshot["full"].as_str().unwrap().to_owned();
    let mut parts = full.trim_end_matches('~').split('~').map(str::to_owned);
    let mut receipt = parts.next().unwrap();
    let mut disclosures: Vec<String> = parts.collect();
    edit(&mut receipt, &mut disclosures);
    let tail: String = disclosures.iter().map(|d| format!("{d}~")).collect();
    snapshot["full"] = format!("{receipt}~{tail}").into();
}

/// Fuente v2 de tres mensajes tras `offset` posiciones de relleno, con la
/// entrega inicial de su último mensaje.
fn delivered_v2(offset: u16) -> SourceCase {
    let mut source = source_v2(3, offset);
    let last = source.position_of(3);
    let preview = source.preview_initial_now(&[last]).unwrap();
    source.decide_now(preview, APPROVE).unwrap();
    source
}

#[test]
fn stored_revision_that_does_not_fit_the_store_is_rejected() {
    let (source, _, _) = delivered(3, &[3]);
    let bytes = damaged(&source, |s| s["revision"] = u64::MAX.into());
    assert_restore_fails(&bytes, "revision", Error::Profile);
}

/// La mayor revisión que cabe en la columna del almacén sí se restaura: el
/// límite es ese y no otro menor.
#[test]
fn stored_revision_at_the_limit_of_the_store_is_restored() {
    let (source, _, _) = delivered(3, &[3]);
    let limit = u64::try_from(i64::MAX).unwrap();
    let bytes = damaged(&source, |s| s["revision"] = limit.into());
    assert_eq!(SourceCase::restore(&bytes).unwrap().revision(), limit);
}

#[test]
fn stored_private_key_that_cannot_be_read_is_rejected() {
    let (source, _, _) = delivered(3, &[3]);
    let bytes = damaged(&source, |s| s["private_der"] = json!([1, 2, 3]));
    assert_restore_fails(&bytes, "private_key", Error::Profile);
}

/// Una clave privada válida que no es la que firmó el recibo: la entrega
/// inicial guardada se comprueba con la clave de su sobre y no la delata, así
/// que solo la comprobación propia, que firma y verifica de nuevo, lo ve.
#[test]
fn stored_private_key_of_another_case_fails_the_self_check() {
    let (source, _, _) = delivered(3, &[3]);
    let (other, _, _) = delivered(3, &[3]);
    let foreign: Value = serde_json::from_slice(&other.snapshot().unwrap()).unwrap();
    let bytes = damaged(&source, |s| {
        s["private_der"] = foreign["private_der"].clone()
    });
    assert_restore_fails(&bytes, "self_check_delivery", Error::Signature);
}

#[test]
fn stored_case_without_its_initial_delivery_is_rejected() {
    let (source, _, _) = delivered(3, &[3]);
    let bytes = damaged(&source, |s| s["initial"] = Value::Null);
    assert_restore_fails(&bytes, "initial_missing", Error::UnknownReceipt);
}

/// La entrega inicial guardada se verifica de nuevo: una copia cambiada
/// después de firmar no la supera.
#[test]
fn stored_initial_delivery_altered_after_signing_is_rejected() {
    let (source, _, initial) = delivered(3, &[3]);
    let altered = String::from_utf8(crate::altered_copy(&initial).unwrap()).unwrap();
    let bytes = damaged(&source, |s| s["initial"] = altered.clone().into());
    assert_restore_fails(&bytes, "initial_verify", Error::Signature);
}

#[test]
fn stored_issuance_whose_receipt_is_not_a_signed_document_is_rejected() {
    let (source, _, _) = delivered(3, &[3]);
    let bytes = damaged(&source, |s| s["full"] = "no-es-un-jws~".into());
    assert_restore_fails(&bytes, "receipt_compact", Error::Format);
}

/// Un JWS bien formado que no es un recibo: la entrega firmada, en su lugar.
#[test]
fn stored_issuance_whose_receipt_is_another_document_is_rejected() {
    let (source, _, initial) = delivered(3, &[3]);
    let envelope: Value = serde_json::from_slice(&initial).unwrap();
    let delivery = envelope["delivery"].as_str().unwrap().to_owned();
    let bytes = damaged(&source, |s| s["full"] = format!("{delivery}~").into());
    assert_restore_fails(&bytes, "receipt_document", Error::Format);
}

#[test]
fn stored_issuance_with_a_disclosure_that_is_not_one_is_rejected() {
    let (source, _, _) = delivered(3, &[3]);
    let bytes = with_disclosures(&source, |all| all.push("!!!".into()));
    assert_restore_fails(&bytes, "sd_jwt", Error::Profile);
}

/// En la v1 todas las posiciones del recibo llevan mensaje: falta el último.
#[test]
fn stored_v1_issuance_missing_a_disclosure_is_rejected() {
    let (source, _, _) = delivered(3, &[3]);
    let bytes = with_disclosures(&source, |all| all.retain(|d| claim_of(d) != "m003"));
    assert_restore_fails(&bytes, "disclosures", Error::Profile);
}

/// En la v2 el tramo es un bloque contiguo: sin el mensaje del medio quedan
/// dos trozos.
#[test]
fn stored_v2_issuance_whose_disclosures_are_not_contiguous_is_rejected() {
    let source = delivered_v2(2);
    let middle = crate::format::claim_name(source.position_of(2));
    let bytes = with_disclosures(&source, |all| all.retain(|d| claim_of(d) != middle));
    assert_restore_fails(&bytes, "disclosures", Error::Profile);
}

#[test]
fn stored_issuance_without_disclosures_is_rejected() {
    let source = delivered_v2(2);
    let bytes = with_disclosures(&source, Vec::clear);
    assert_restore_fails(&bytes, "disclosures", Error::Profile);
}

/// Una revelación de más, contigua al tramo pero fuera del recibo: por
/// delante de la primera posición o por detrás de la última.
#[test]
fn stored_issuance_with_a_disclosure_outside_the_receipt_is_rejected() {
    for (offset, outside) in [(0, "m000"), (13, "m017")] {
        let source = delivered_v2(offset);
        let bytes = with_disclosures(&source, |all| {
            all.push(disclosure(outside, "Texto ficticio"));
        });
        assert_restore_fails(&bytes, "disclosures", Error::Profile);
    }
}

/// Una posición tiene una sola revelación. Con una segunda para la misma,
/// esté antes o después de la auténtica, lo guardado no se restaura: da igual
/// cuál de las dos se leyera, porque no se llega a usar ninguna.
#[test]
fn stored_issuance_with_two_disclosures_for_one_position_is_rejected() {
    let (source, _, _) = delivered(3, &[3]);
    for forged_first in [false, true] {
        let bytes = with_disclosures(&source, |disclosures| {
            let forged = disclosure(&claim_of(&disclosures[0]), "OTRO_TEXTO_SINTETICO");
            let at = if forged_first { 0 } else { disclosures.len() };
            disclosures.insert(at, forged);
        });
        assert_restore_fails(&bytes, "disclosures", Error::Profile);
    }
}

#[test]
fn stored_issuance_with_a_disclosure_that_names_no_position_is_rejected() {
    let source = delivered_v2(2);
    let bytes = with_disclosures(&source, |all| {
        all.push(disclosure("otra", "Texto ficticio"));
    });
    assert_restore_fails(&bytes, "disclosures", Error::Profile);
}

/// Las revelaciones están todas y en su sitio, pero una lleva un mensaje que
/// el formato no admite: la emisión no tiene la forma de una entrega válida.
#[test]
fn stored_issuance_with_a_blank_message_is_rejected_by_its_structure() {
    let (source, _, _) = delivered(3, &[3]);
    let bytes = with_disclosures(&source, |all| {
        all.retain(|d| claim_of(d) != "m002");
        all.push(disclosure("m002", " "));
    });
    assert_restore_fails(&bytes, "structure", Error::Profile);
}

#[test]
fn stored_grant_that_is_not_a_readable_envelope_is_rejected() {
    let (source, id, _) = granted_source();
    let bytes = damaged(&source, |s| s["grants"][&id] = "{}".into());
    assert_restore_fails(&bytes, "grant_envelope", Error::Format);
}

#[test]
fn stored_history_with_an_identifier_that_is_not_one_is_rejected() {
    let (source, _, _) = granted_source();
    let bytes = damaged(&source, |s| {
        s["request_history"]["no-es-un-uuid"] = 1.into()
    });
    assert_restore_fails(&bytes, "history", Error::Format);
}
