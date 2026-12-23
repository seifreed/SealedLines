//! Pruebas del emisor. Aquí queda lo que comparten; cada tema tiene su archivo.
use super::SourceCase;
use crate::{
    Decision, Error, FrozenLine, ImportResult, ViewerCase, VisibleLine,
    entropy::uniform,
    test_support::{
        Document, FormatVersion as _, ReceiptLayout as _, SystemTimed as _, issue_v1, read_compact,
        read_document,
    },
    verify_initial,
};
use affinidi_sd_jwt::{JwtSigner, SdHasher, SdJwt, Sha256Hasher};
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

/// Mayor desplazamiento de un tramo de `count` mensajes en su cubo.
fn padded_slack(count: u16) -> u16 {
    let bucket = [16, 32, 64, 128, 256]
        .into_iter()
        .find(|bucket| *bucket >= count)
        .unwrap();
    bucket - count
}
/// Tramo sintético v2 con el desplazamiento fijado o aleatorio.
fn source_v2(n: u16, offset: Option<u16>) -> SourceCase {
    SourceCase::issue_padded(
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
        offset.unwrap_or_else(|| uniform(padded_slack(n))),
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

mod consent;
mod integrity;
mod log;
mod padded;
mod permissions;
