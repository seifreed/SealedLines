//! Al restaurar un expediente, cada entrega guardada se verifica entera,
//! pero el recibo, que todas llevan, se comprueba una sola vez mientras sea
//! el mismo byte a byte y la clave la misma. Comprobarlo cuesta lo mismo en
//! cada entrega y no puede dar otra respuesta; repetirlo hacía que cada
//! restauración creciera el doble de rápido con el número de ampliaciones.
//!
//! Se cuenta por lo que consta en el registro, no por el reloj: cada lectura
//! de un recibo deja un `document.read` y cada entrega comprobada un
//! `signature.verified`. Lo que no es ese mismo recibo, o lo es con otra
//! clave, se comprueba entero y se rechaza donde se rechazaba.
use super::restore_rejections::{assert_restore_fails, damaged};
use super::*;
use crate::test_support::TestEntropy;

const RECEIPT_TYPE: &str = "sealedlines+sd-jwt";
const DELIVERY_TYPE: &str = "sealedlines-delivery+jwt";

/// Fuente de cinco mensajes que entregó el 5 y después concedió `grants`
/// ampliaciones, y el lector que las incorporó. El 1 nunca se entrega: así
/// ninguna concesión deja todo el tramo a la vista.
fn exchanged(grants: u16) -> (SourceCase, ViewerCase) {
    let (mut source, mut viewer, _) = delivered(5, &[5]);
    for position in (5 - grants..5).rev() {
        let request = viewer.make_request(position, &mut TestEntropy).unwrap();
        let grant = grant_of(&mut source, &request, APPROVE);
        assert_eq!(viewer.incorporate(&grant), Ok(ImportResult::Applied));
    }
    (source, viewer)
}

/// Recibos leídos y entregas comprobadas mientras corre `run`.
fn counted<T>(run: impl FnOnce() -> T) -> (T, usize, usize) {
    let (out, events) = capture(run);
    let receipts = named(&events, "document.read")
        .iter()
        .filter(|event| event["kind"] == "receipt")
        .count();
    (out, receipts, named(&events, "signature.verified").len())
}

/// El lector comprueba el recibo una vez, tenga las ampliaciones que tenga,
/// y sigue comprobando cada una de sus entregas.
#[test]
fn restored_viewer_checks_its_receipt_once_and_every_delivery() {
    for grants in [0, 1, 3] {
        let (_, viewer) = exchanged(grants);
        let stored = viewer.snapshot().unwrap();
        let (restored, receipts, deliveries) = counted(|| ViewerCase::restore(&stored));
        let restored = restored.unwrap();
        assert_eq!(receipts, 1, "{grants}");
        assert_eq!(deliveries, usize::from(grants) + 1);
        assert!(restored.visible_lines() == viewer.visible_lines());
        assert_eq!(*restored.snapshot().unwrap(), *stored);
    }
}

/// La fuente lee su recibo guardado, lo comprueba con la entrega inicial y
/// otra vez al firmar y verificar la emisión completa, que no hereda nada:
/// tres lecturas, tenga las ampliaciones que tenga.
#[test]
fn restored_source_checks_its_receipt_the_same_times_whatever_it_granted() {
    for grants in [0, 1, 3] {
        let (source, _) = exchanged(grants);
        let stored = source.snapshot().unwrap();
        let (restored, receipts, deliveries) = counted(|| SourceCase::restore(&stored));
        let restored = restored.unwrap();
        assert_eq!(receipts, 3, "{grants}");
        // La inicial, cada ampliación y la emisión completa.
        assert_eq!(deliveries, usize::from(grants) + 2);
        assert_eq!(restored.authorized(), source.authorized());
    }
}

/// Fuera de una restauración no se recuerda nada: cada entrega que llega se
/// verifica con su recibo, y el recibo se lee una vez por entrega.
#[test]
fn every_incoming_delivery_checks_its_own_receipt_once() {
    let (mut source, mut viewer, initial) = delivered(4, &[4]);
    let (verified, receipts, deliveries) = counted(|| verify_initial(&initial).map(|_| ()));
    assert_eq!((verified, receipts, deliveries), (Ok(()), 1, 1));
    for position in [3, 2] {
        let request = viewer.make_request(position, &mut TestEntropy).unwrap();
        let grant = grant_of(&mut source, &request, APPROVE);
        let (applied, receipts, deliveries) = counted(|| viewer.incorporate(&grant));
        assert_eq!(applied, Ok(ImportResult::Applied));
        assert_eq!((receipts, deliveries), (1, 1));
    }
}

/// La ampliación `grant`, firmada por `outer`, con su recibo firmado de
/// nuevo por `inner`: el mismo contenido, otra firma y, por tanto, otros
/// bytes y otro identificador, que la entrega declara.
fn with_receipt_signed_by(grant: &[u8], inner: &SourceCase, outer: &SourceCase) -> Vec<u8> {
    let mut envelope: Value = serde_json::from_slice(grant).unwrap();
    let (_, payload) = read_compact(envelope["delivery"].as_str().unwrap()).unwrap();
    let mut delivery: Value = serde_json::from_slice(&payload).unwrap();
    let presentation = delivery["presentation"].as_str().unwrap().to_owned();
    let (receipt, disclosures) = presentation.split_once('~').unwrap();
    let (_, receipt) = read_compact(receipt).unwrap();
    let receipt: Value = serde_json::from_slice(&receipt).unwrap();
    let receipt = sign_as(inner, RECEIPT_TYPE, &receipt);
    delivery["receiptId"] = Sha256Hasher.hash_b64(receipt.as_bytes()).into();
    delivery["presentation"] = format!("{receipt}~{disclosures}").into();
    resigned(&mut envelope, &delivery, outer)
}

/// El sobre con su entrega firmada por `signer`.
fn resigned(envelope: &mut Value, delivery: &Value, signer: &SourceCase) -> Vec<u8> {
    envelope["delivery"] = sign_as(signer, DELIVERY_TYPE, delivery).into();
    serde_json::to_vec(&envelope).unwrap()
}

fn text(file: &[u8]) -> Value {
    String::from_utf8(file.to_vec()).unwrap().into()
}

/// La única ampliación que la fuente guarda: su petición y sus bytes, por
/// las vías públicas de la instantánea y de «exportar otra vez».
fn only_grant(source: &SourceCase) -> (String, Vec<u8>) {
    let grants = stored(source)["grants"].clone();
    let ids: Vec<&String> = grants.as_object().unwrap().keys().collect();
    assert_eq!(ids.len(), 1);
    let bytes = source.retry_export(Some(ids[0])).unwrap().to_vec();
    (ids[0].clone(), bytes)
}

/// Una ampliación guardada cuyo recibo no es el ya comprobado no se da por
/// buena: firmada la entrega por la clave del expediente, pero con el recibo
/// firmado por otra, falla en la firma del recibo, en la fuente y en el
/// lector, antes de mirar de qué recibo dice ser.
#[test]
fn stored_grant_with_a_receipt_that_is_not_the_checked_one_is_checked_whole() {
    let (source, viewer) = exchanged(1);
    let (stranger, _) = exchanged(0);
    let (id, grant) = only_grant(&source);
    let forged = with_receipt_signed_by(&grant, &stranger, &source);
    let bytes = damaged(&source, |s| s["grants"][&id] = text(&forged));
    assert_restore_fails(&bytes, "grant_verify", Error::Signature);

    let mut stored: Value = serde_json::from_slice(&viewer.snapshot().unwrap()).unwrap();
    stored["deliveries"] = json!([text(&forged)]);
    let stored = serde_json::to_vec(&stored).unwrap();
    let (restored, events) = capture(|| ViewerCase::restore(&stored).map(|_| ()));
    assert_eq!(restored, Err(Error::Signature));
    let rejected = named(&events, "signature.rejected");
    assert_eq!(rejected.len(), 1);
    assert_eq!(rejected[0]["step"], "receipt_jws");
    assert_eq!(rejected[0]["reason"], "signature");
    let failed = named(&events, "case.restore_failed");
    assert_eq!(failed.len(), 1);
    assert_eq!(failed[0]["step"], "delivery");
}

/// El recibo comprobado lo está con una clave. Un expediente guardado con
/// la clave privada de otro, y sus ampliaciones firmadas con ella, lleva el
/// mismo recibo que la entrega inicial ya comprobó con la clave de su
/// sobre: con la clave del expediente ese recibo no vale, y se dice en la
/// ampliación, sin esperar a que falle la emisión completa.
#[test]
fn stored_receipt_checked_with_one_key_is_checked_again_with_another() {
    let (source, _) = exchanged(1);
    let (stranger, _) = exchanged(0);
    let (id, grant) = only_grant(&source);
    let mut envelope: Value = serde_json::from_slice(&grant).unwrap();
    let (_, payload) = read_compact(envelope["delivery"].as_str().unwrap()).unwrap();
    let delivery: Value = serde_json::from_slice(&payload).unwrap();
    let grant = resigned(&mut envelope, &delivery, &stranger);
    let theirs: Value = serde_json::from_slice(&stranger.snapshot().unwrap()).unwrap();
    let bytes = damaged(&source, |s| {
        s["private_der"] = theirs["private_der"].clone();
        s["grants"][&id] = text(&grant);
    });
    assert_restore_fails(&bytes, "grant_verify", Error::Signature);
}
