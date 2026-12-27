//! Pruebas del emisor. Aquí queda lo que comparten; cada tema tiene su archivo.
use super::SourceCase;
use crate::{
    Decision, Error, FrozenLine, ImportResult, ViewerCase, VisibleLine,
    entropy::uniform,
    test_support::{
        Document, FormatVersion as _, ReceiptLayout as _, SystemTimed as _, TestEntropy, issue_v1,
        read_compact, read_document,
    },
    verify_initial,
};
use affinidi_sd_jwt::{SdHasher, SdJwt, Sha256Hasher};
use base64::{Engine, prelude::BASE64_URL_SAFE_NO_PAD};
use serde_json::{Value, json};
use std::{collections::BTreeSet, time::Instant};
/// Aprobar una vista que no deja todo el tramo a la vista.
const APPROVE: Decision = Decision::Approve { confirm_all: false };
/// Aprobar confirmando que todo el tramo quedará visible.
const APPROVE_ALL: Decision = Decision::Approve { confirm_all: true };
fn source(n: u16) -> SourceCase {
    issue_v1(
        (1..=n)
            .map(|p| FrozenLine {
                alias: "A".into(),
                text: format!("MARCADOR_SINTETICO_{p:03}"),
            })
            .collect(),
        "Destino de prueba".into(),
    )
    .unwrap()
}

use sealedlines_diagnostics::testing::{capture, capture_lines, named};
use sealedlines_diagnostics::{Config, Format};

/// Tramo sintético v2 tras `offset` posiciones de relleno. El desplazamiento
/// se fija aquí: ninguna prueba que lo use depende de dónde caiga el tramo.
/// Lo sortean las que emiten con `SourceCase::new_v2`, que no afirman nada
/// de una posición concreta. La clave, las sales y los identificadores
/// salen en todas del azar del sistema.
fn source_v2(n: u16, offset: u16) -> SourceCase {
    super::fixed::issue(
        (1..=n)
            .map(|p| FrozenLine {
                alias: "A".into(),
                text: if p == n {
                    "MENSAJE_REVELADO_SINTETICO".into()
                } else {
                    format!("MARCADOR_SINTETICO_{p:03}")
                },
            })
            .collect(),
        "Destino de prueba".into(),
        offset,
        &mut TestEntropy,
    )
    .unwrap()
}
/// Contenido firmado de la entrega y del recibo de un archivo de intercambio.
fn signed(file: &[u8]) -> (Value, Value) {
    let envelope = read_document(Document::Envelope, file).unwrap();
    let (_, payload) = read_compact(envelope["delivery"].as_str().unwrap()).unwrap();
    let delivery = read_document(Document::Delivery, &payload).unwrap();
    let receipt = delivery["presentation"]
        .as_str()
        .unwrap()
        .split('~')
        .next()
        .unwrap();
    let (_, payload) = read_compact(receipt).unwrap();
    let receipt = read_document(Document::Receipt, &payload).unwrap();
    (delivery, receipt)
}

/// Emite por la vía pública la entrega inicial de `slots`: vista previa y
/// aprobación, confirmando por si deja todo el tramo a la vista.
fn issue_initial(source: &mut SourceCase, slots: &[u16]) -> Vec<u8> {
    let preview = source.preview_initial_now(slots).unwrap();
    source.decide_now(preview, APPROVE_ALL).unwrap().unwrap()
}

/// Lo que el expediente guarda, tal como lo escribe su instantánea: la vía
/// pública para mirar lo que recuerda (negativas, historial, ampliaciones)
/// sin leer sus campos. Solo hay instantánea tras la entrega inicial.
fn stored(source: &SourceCase) -> Value {
    serde_json::from_slice(&source.snapshot().unwrap()).unwrap()
}

/// Firma un contenido con la clave del expediente, tomada de su instantánea
/// como la tomaría quien tuviera el almacén abierto: material adverso con
/// firmas válidas, sin tocar el firmante del expediente.
fn sign_as(source: &SourceCase, typ: &str, payload: &Value) -> String {
    let der: Vec<u8> = serde_json::from_value(stored(source)["private_der"].clone()).unwrap();
    let mut header = jsonwebtoken::Header::new(jsonwebtoken::Algorithm::ES256);
    header.typ = Some(typ.into());
    jsonwebtoken::encode(
        &header,
        payload,
        &jsonwebtoken::EncodingKey::from_ec_der(&der),
    )
    .unwrap()
}

/// Entrega de esas posiciones del recibo de `source`, firmada con su clave
/// y, si se da, como respuesta a esa petición. Es lo que la vía pública no
/// deja pedir (una segunda entrega inicial, una ampliación con el
/// identificador que se quiera), hecho con lo que el expediente guarda: su
/// emisión completa, su clave y el sobre de su entrega inicial.
fn signed_delivery(source: &SourceCase, slots: &[u16], request_id: Option<&str>) -> Vec<u8> {
    let stored = stored(source);
    let full = stored["full"].as_str().unwrap().trim_end_matches('~');
    let mut parts = full.split('~');
    let receipt = parts.next().unwrap();
    let names: Vec<String> = slots.iter().map(|slot| format!("m{slot:03}")).collect();
    let disclosed: String = parts
        .filter(|disclosure| {
            let bytes = BASE64_URL_SAFE_NO_PAD.decode(disclosure).unwrap();
            let content: Value = serde_json::from_slice(&bytes).unwrap();
            names.iter().any(|name| content[1] == name.as_str())
        })
        .map(|disclosure| format!("{disclosure}~"))
        .collect();
    let initial: Value = serde_json::from_slice(source.retry_export(None).unwrap()).unwrap();
    let kind = if request_id.is_some() {
        "grant"
    } else {
        "initial"
    };
    let mut delivery = json!({
        "v": initial["v"],
        "kind": kind,
        "receiptId": source.receipt_id(),
        "slots": slots,
        "presentation": format!("{receipt}~{disclosed}"),
    });
    let mut envelope = json!({"v": initial["v"], "kind": kind});
    match request_id {
        Some(id) => delivery["requestId"] = id.into(),
        None => envelope["key"] = initial["key"].clone(),
    }
    envelope["delivery"] = sign_as(source, "sealedlines-delivery+jwt", &delivery).into();
    serde_json::to_vec(&envelope).unwrap()
}

/// Clave pública de la fuente, como viaja en el sobre de su entrega inicial.
fn key_of(initial: &[u8]) -> Value {
    let envelope: Value = serde_json::from_slice(initial).unwrap();
    envelope["key"].clone()
}

/// Fuente de `n` mensajes con la entrega inicial de `slots` ya emitida, el
/// lector que la abrió y los bytes de esa entrega.
fn delivered(n: u16, slots: &[u16]) -> (SourceCase, ViewerCase, Vec<u8>) {
    let mut source = source(n);
    let preview = source.preview_initial_now(slots).unwrap();
    let initial = source.decide_now(preview, APPROVE).unwrap().unwrap();
    let viewer = ViewerCase::open(verify_initial(&initial).unwrap());
    (source, viewer, initial)
}

/// La fuente concede la petición con la decisión dada.
fn grant_of(source: &mut SourceCase, request: &[u8], decision: Decision) -> Vec<u8> {
    let preview = source.preview_request_now(request).unwrap();
    source.decide_now(preview, decision).unwrap().unwrap()
}

/// Identificador de una petición, tal como viaja en su sobre.
fn request_id(request: &[u8]) -> String {
    let envelope: Value = serde_json::from_slice(request).unwrap();
    envelope["requestId"].as_str().unwrap().to_owned()
}

mod consent;
mod integrity;
mod issuance;
mod log;
mod log_restore;
mod padded;
mod padded_shape;
mod padded_versions;
mod permissions;
mod receipt_once;
mod rejections;
mod requests;
mod restore_damage;
mod restore_order;
mod restore_rejections;
mod self_check;
mod views;
