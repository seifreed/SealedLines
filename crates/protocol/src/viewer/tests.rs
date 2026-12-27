//! Pruebas del visor. Aquí queda lo que comparten; cada tema tiene su archivo.
use super::*;
use crate::test_support::{Document, FormatVersion as _, read_compact, read_document};
use crate::{DeliveryKind, Operation};
use sealedlines_diagnostics::testing::{capture, named};
use serde_json::Value;

const INITIAL: &[u8] = include_bytes!("../../../../examples/interop/01-inicial.slines");
const GRANT: &[u8] = include_bytes!("../../../../examples/interop/03-ampliacion.slines");
const OTHER: &[u8] = include_bytes!("../../../../examples/interop/05-otro-recibo.slines");
const REQUEST: &[u8] = include_bytes!("../../../../examples/interop/02-pedir-contexto.slines");
const INITIAL_V2: &[u8] = include_bytes!("../../../../examples/interop-v2/01-inicial.slines");
const REQUEST_V2: &[u8] =
    include_bytes!("../../../../examples/interop-v2/02-pedir-contexto.slines");
const GRANT_V2: &[u8] = include_bytes!("../../../../examples/interop-v2/03-ampliacion.slines");
const FILLER_V2: &[u8] = include_bytes!("../../../../examples/interop-v2/04-pedir-relleno.slines");

/// Expediente recién abierto con la entrega inicial del ejemplo.
fn case() -> ViewerCase {
    ViewerCase::open(verify_initial(INITIAL).unwrap())
}
/// El mismo expediente con la petición del ejemplo ya pendiente: la
/// ampliación del ejemplo le corresponde.
fn case_awaiting_grant() -> ViewerCase {
    let mut case = case();
    request_as_in(&mut case, REQUEST);
    case
}
/// Fuente de azar que entrega unos bytes ya escritos y después falla: con
/// ella una operación repite, paso a paso, lo que hizo con ese mismo azar.
struct Replayed(Vec<u8>);
impl crate::Entropy for Replayed {
    fn fill(&mut self, bytes: &mut [u8]) -> Result<(), crate::EntropyUnavailable> {
        if self.0.len() < bytes.len() {
            return Err(crate::EntropyUnavailable);
        }
        let rest = self.0.split_off(bytes.len());
        bytes.copy_from_slice(&self.0);
        self.0 = rest;
        Ok(())
    }
}
/// Hace en `case` la petición de un ejemplo como la hace la aplicación, con
/// [`ViewerCase::make_request`] y el azar del que salió su identificador, y
/// devuelve sus bytes. El expediente queda en un estado que la API produce,
/// y la petición creada es, campo a campo, la del ejemplo.
fn request_as_in(case: &mut ViewerCase, example: &[u8]) -> Vec<u8> {
    let example = read_document(Document::Envelope, example).unwrap();
    let id = uuid::Uuid::parse_str(example["requestId"].as_str().unwrap()).unwrap();
    let mut entropy = Replayed(id.as_bytes().to_vec());
    let made = case
        .make_request(position(&example["slot"]), &mut entropy)
        .unwrap();
    assert_eq!(read_document(Document::Envelope, &made).unwrap(), example);
    made
}
/// La entrega inicial con una posición cambiada después de firmar.
fn tampered() -> Vec<u8> {
    use base64::{Engine, prelude::BASE64_URL_SAFE_NO_PAD};
    let mut envelope: Value = serde_json::from_slice(INITIAL).unwrap();
    let (_, payload) = read_compact(envelope["delivery"].as_str().unwrap()).unwrap();
    let mut payload: Value = serde_json::from_slice(&payload).unwrap();
    payload["slots"] = serde_json::json!([2]);
    let parts: Vec<_> = envelope["delivery"].as_str().unwrap().split('.').collect();
    envelope["delivery"] = format!(
        "{}.{}.{}",
        parts[0],
        BASE64_URL_SAFE_NO_PAD.encode(serde_json::to_vec(&payload).unwrap()),
        parts[2]
    )
    .into();
    serde_json::to_vec(&envelope).unwrap()
}
fn position(value: &Value) -> u16 {
    u16::try_from(value.as_u64().unwrap()).unwrap()
}
fn positions(value: &Value) -> Vec<u16> {
    value.as_array().unwrap().iter().map(position).collect()
}
fn revealed(case: &ViewerCase) -> Vec<u16> {
    case.visible_lines()
        .iter()
        .filter_map(|line| match line {
            VisibleLine::Revealed { position, .. } => Some(*position),
            VisibleLine::Private { .. } => None,
        })
        .collect()
}
/// Ningún evento por encima del detalle.
fn quiet_above_debug(events: &[Value]) -> bool {
    events
        .iter()
        .all(|e| !matches!(e["level"].as_str(), Some("INFO" | "WARN" | "ERROR")))
}

mod deliveries;
mod forged;
mod guards;
mod interop;
mod log_incorporate;
mod log_restore;
mod log_verify;
mod padded;
