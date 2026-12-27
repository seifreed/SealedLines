//! Restaurar un expediente de emisión dañado de dos maneras a la vez: el
//! fallo de integridad que consta es el del paso que se comprueba antes. El
//! orden de los pasos decide el error que recibe quien llama y el paso que
//! queda en el registro, y aquí se fija entero: cada daño contra todos los
//! que se comprueban después.
use super::restore_damage::{disclosure, edit_issuance};
use super::restore_rejections::{
    OTHER_REQUEST, assert_restore_fails, damaged, grant_of_another_receipt, granted_source, text,
};
use super::*;

/// Identificador de petición con la forma del formato que se ordena detrás
/// de cualquier otro: su ampliación se restaura la última.
const LAST_REQUEST: &str = "ffffffff-ffff-4fff-bfff-ffffffffffff";

/// La revelación guarda esa declaración. Una que no se deja leer, ninguna.
fn names(disclosure: &str, claim: &str) -> bool {
    let decoded = BASE64_URL_SAFE_NO_PAD
        .decode(disclosure)
        .unwrap_or_default();
    let content: Value = serde_json::from_slice(&decoded).unwrap_or_default();
    content[1] == claim
}

/// Un daño de la instantánea: qué parte toca, cómo, y el paso y el error con
/// que la restauración lo rechaza.
struct Damage {
    /// Parte de la instantánea que cambia: dos daños de la misma no se
    /// combinan, porque el segundo desharía el primero.
    part: &'static str,
    edit: Box<dyn Fn(&mut Value)>,
    step: &'static str,
    error: Error,
}

fn damage(
    part: &'static str,
    step: &'static str,
    error: Error,
    edit: impl Fn(&mut Value) + 'static,
) -> Damage {
    Damage {
        part,
        edit: Box::new(edit),
        step,
        error,
    }
}

/// Los daños de un expediente con su entrega inicial y una ampliación, en
/// el orden en que la restauración comprueba cada cosa.
fn damages(source: &SourceCase, id: &str, grant: &[u8]) -> Vec<Damage> {
    let mut all = own_damages();
    all.extend(issuance_damages(source));
    all.extend(initial_damages(source));
    all.extend(grant_damages(source, id, grant));
    all.extend(closing_damages());
    all
}

/// Lo que la instantánea dice de sí misma: revisión, rótulo y clave.
fn own_damages() -> Vec<Damage> {
    vec![
        damage("revision", "revision", Error::Profile, |s| {
            s["revision"] = u64::MAX.into();
        }),
        damage("label", "label", Error::Profile, |s| {
            s["label"] = " ".into()
        }),
        damage("key", "private_key", Error::Profile, |s| {
            s["private_der"] = json!([1, 2, 3]);
        }),
    ]
}

/// La emisión completa guardada: su recibo y sus revelaciones.
fn issuance_damages(source: &SourceCase) -> Vec<Damage> {
    let initial = source.retry_export(None).unwrap().to_vec();
    let envelope: Value = serde_json::from_slice(&initial).unwrap();
    let delivery_jws = envelope["delivery"].as_str().unwrap().to_owned();
    vec![
        damage("receipt", "receipt_compact", Error::Format, |s| {
            edit_issuance(s, |receipt, _| *receipt = "no-es-un-jws".into());
        }),
        damage("receipt", "receipt_document", Error::Format, move |s| {
            edit_issuance(s, |receipt, _| receipt.clone_from(&delivery_jws));
        }),
        damage("unreadable", "sd_jwt", Error::Profile, |s| {
            edit_issuance(s, |_, all| all.push("!!!".into()));
        }),
        damage("span", "disclosures", Error::Profile, |s| {
            edit_issuance(s, |_, all| all.retain(|d| !names(d, "m001")));
        }),
        damage("message", "structure", Error::Profile, |s| {
            edit_issuance(s, |_, all| {
                all.retain(|d| !names(d, "m002"));
                all.push(disclosure("m002", " "));
            });
        }),
    ]
}

/// La entrega inicial guardada.
fn initial_damages(source: &SourceCase) -> Vec<Damage> {
    let initial = source.retry_export(None).unwrap().to_vec();
    let altered = text(&crate::altered_copy(&initial).unwrap());
    let (_, _, foreign) = delivered(3, &[3]);
    let foreign = text(&foreign);
    vec![
        damage("initial", "initial_missing", Error::UnknownReceipt, |s| {
            s["initial"] = Value::Null;
        }),
        damage("initial", "initial_verify", Error::Signature, move |s| {
            s["initial"] = altered.clone();
        }),
        damage(
            "initial",
            "initial_receipt",
            Error::ReceiptConflict,
            move |s| {
                s["initial"] = foreign.clone();
            },
        ),
    ]
}

/// La ampliación guardada de la petición `id`.
fn grant_damages(source: &SourceCase, id: &str, grant: &[u8]) -> Vec<Damage> {
    let initial = text(source.retry_export(None).unwrap());
    let unsigned = json!({"v":1,"kind":"grant"});
    let empty = sign_as(source, "sealedlines-delivery+jwt", &unsigned);
    let empty = serde_json::to_vec(&json!({"v":1,"kind":"grant","delivery":empty})).unwrap();
    let altered = text(&crate::altered_copy(grant).unwrap());
    let other_receipt = text(&grant_of_another_receipt(source, grant));
    let filed = |grant: Value| {
        let id = id.to_owned();
        move |s: &mut Value| s["grants"][&id] = grant.clone()
    };
    let (misfiled, owner) = (text(grant), id.to_owned());
    vec![
        damage("grant", "grant_envelope", Error::Format, filed("{}".into())),
        damage("grant", "grant_kind", Error::Profile, filed(initial)),
        damage("grant", "grant_payload", Error::Format, filed(text(&empty))),
        damage("grant", "grant_request", Error::RequestMismatch, move |s| {
            s["grants"] = json!({ OTHER_REQUEST: misfiled.clone() });
            s["request_history"] = json!({ &owner: 2, OTHER_REQUEST: 2 });
        }),
        damage("grant", "grant_verify", Error::Signature, filed(altered)),
        damage(
            "grant",
            "grant_receipt",
            Error::ReceiptConflict,
            filed(other_receipt),
        ),
    ]
}

/// Lo que se comprueba al final: las negativas, el historial y la
/// comprobación propia.
fn closing_damages() -> Vec<Damage> {
    vec![
        damage("denied", "denied", Error::Profile, |s| {
            s["denied"] = json!([0])
        }),
        damage("history", "history", Error::RequestMismatch, |s| {
            s["request_history"][LAST_REQUEST] = 9.into();
        }),
        // Todo está y tiene su forma, pero un mensaje no es el que el recibo
        // resume: solo lo ve la comprobación propia, que es la última.
        damage("span", "self_check_delivery", Error::Profile, |s| {
            edit_issuance(s, |_, all| {
                all.retain(|d| !names(d, "m001"));
                all.push(disclosure("m001", "OTRO_TEXTO_SINTETICO"));
            });
        }),
    ]
}

/// Cada daño, solo, da su paso; con cualquiera de los que se comprueban
/// después, sigue dando el suyo.
#[test]
fn stored_case_damaged_twice_fails_at_the_step_that_is_checked_first() {
    let (source, id, grant) = granted_source();
    let damages = damages(&source, &id, &grant);
    for (at, first) in damages.iter().enumerate() {
        let alone = damaged(&source, |s| (first.edit)(s));
        assert_restore_fails(&alone, first.step, first.error);
        for later in damages.iter().skip(at + 1) {
            if later.part == first.part {
                continue;
            }
            let both = damaged(&source, |s| {
                (first.edit)(s);
                (later.edit)(s);
            });
            let (result, events) = capture(|| SourceCase::restore(&both).map(|_| ()));
            let pair = format!("{} y {}", first.step, later.step);
            assert_eq!(result, Err(first.error), "{pair}");
            let failed = named(&events, "case.restore_failed");
            assert_eq!(failed.len(), 1, "{pair}");
            assert_eq!(failed[0]["step"], first.step, "{pair}");
        }
    }
}

/// Dentro de una ampliación guardada: la petición bajo la que consta se
/// coteja antes de verificarla, así que una archivada bajo otra petición lo
/// es aunque además su firma no valga o sea de otro recibo.
#[test]
fn stored_grant_filed_under_another_request_is_named_before_it_is_verified() {
    let (source, id, grant) = granted_source();
    let altered = text(&crate::altered_copy(&grant).unwrap());
    let other_receipt = text(&grant_of_another_receipt(&source, &grant));
    for misfiled in [altered, other_receipt] {
        let bytes = damaged(&source, |s| {
            s["grants"] = json!({ OTHER_REQUEST: misfiled.clone() });
            s["request_history"] = json!({ &id: 2, OTHER_REQUEST: 2 });
        });
        assert_restore_fails(&bytes, "grant_request", Error::RequestMismatch);
    }
}

/// La posición de una ampliación se coteja con el historial antes de
/// anotarla como expuesta: una que no es la que el historial dice para su
/// petición lo es aunque además repita una posición ya expuesta.
#[test]
fn stored_grant_against_its_history_is_named_before_its_position_is_counted() {
    let (source, _, grant) = granted_source();
    let mut envelope: Value = serde_json::from_slice(&grant).unwrap();
    let (mut delivery, _) = signed(&grant);
    delivery["requestId"] = LAST_REQUEST.into();
    envelope["delivery"] = sign_as(&source, "sealedlines-delivery+jwt", &delivery).into();
    let again = text(&serde_json::to_vec(&envelope).unwrap());
    let filed = |position: u16| {
        damaged(&source, |s| {
            s["grants"][LAST_REQUEST] = again.clone();
            s["request_history"][LAST_REQUEST] = position.into();
        })
    };
    // Con su posición en el historial, lo que falla es que ya está expuesta.
    assert_restore_fails(&filed(2), "grant_duplicate", Error::AlreadyExposed);
    assert_restore_fails(&filed(1), "grant_history", Error::RequestMismatch);
}

/// La posición del historial se mira antes de leer su petición: una que el
/// recibo no tiene lo es aunque además su identificador no sea uno.
#[test]
fn stored_history_beyond_the_receipt_is_named_before_its_identifier_is_read() {
    let (source, _, _) = granted_source();
    let filed = |position: u16| {
        damaged(&source, |s| {
            s["request_history"]["no-es-un-uuid"] = position.into();
        })
    };
    assert_restore_fails(&filed(3), "history", Error::Format);
    assert_restore_fails(&filed(9), "history", Error::RequestMismatch);
}
