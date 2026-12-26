//! Entrega: recibo firmado y revelaciones de las posiciones compartidas.
use super::{
    Rejection, because,
    compact::read_compact,
    decode, decode_exact,
    envelope::{PRESENTATION, RECEIPT_ID, REQUEST_ID, SLOTS, kind_of},
    nested, over, read_disclosure,
};
use crate::{
    DeliveryKind, Error, FrozenLine,
    format::{self, PRESENTATION_SEPARATOR},
    limits::{DIGEST_BYTES, DISCLOSURE_LIMIT, PRESENTATION_LIMIT, RECEIPT_LIMIT},
};
use serde_json::Value;

/// Contenido firmado de una entrega, con estructura válida. El esquema exige
/// cada campo, así que quien la recibe no pregunta si lo trae. No acredita
/// ninguna firma.
pub(crate) struct Delivery {
    /// Versión de formato.
    pub(crate) version: u8,
    /// Clase de entrega que declara.
    pub(crate) kind: DeliveryKind,
    /// Identificador del recibo que declara.
    pub(crate) receipt_id: String,
    /// Petición a la que responde una ampliación.
    pub(crate) request_id: Option<String>,
    /// Posiciones que dice revelar, en orden creciente.
    pub(crate) slots: Vec<u16>,
    /// Presentación SD-JWT: el recibo y sus revelaciones.
    pub(crate) presentation: String,
    /// Mensaje de cada revelación con la posición que nombra, en el orden
    /// en que viajan.
    pub(crate) disclosed: Vec<(u16, FrozenLine)>,
}

/// Lee de una entrega lo que declara, con las reglas que el esquema no expresa.
pub(super) fn read(value: &Value) -> Result<Delivery, Rejection> {
    let text = |name: &str| value.get(name).and_then(Value::as_str);
    let version = format::declared_version(value).ok_or(Error::Format)?;
    let kind = kind_of(value)
        .and_then(DeliveryKind::of)
        .ok_or(Error::Format)?;
    let slots = value
        .get(SLOTS)
        .and_then(format::positions)
        .ok_or(Error::Format)?;
    if !slots.is_sorted_by(|before, after| before < after) {
        return Err(because("slot_order", Error::Profile));
    }
    let receipt_id = text(RECEIPT_ID).ok_or(Error::Format)?;
    decode_exact::<DIGEST_BYTES>(receipt_id)?;
    let presentation = text(PRESENTATION).ok_or(Error::Format)?;
    if presentation.len() > PRESENTATION_LIMIT {
        return Err(over(PRESENTATION_LIMIT));
    }
    let mut parts = presentation.split(PRESENTATION_SEPARATOR);
    let receipt = parts.next().ok_or(Error::Format)?;
    if receipt.len() > RECEIPT_LIMIT {
        return Err(over(RECEIPT_LIMIT));
    }
    read_compact(receipt).map_err(nested)?;
    let mut disclosed = Vec::new();
    for disclosure in parts.filter(|p| !p.is_empty()) {
        if disclosure.len() > DISCLOSURE_LIMIT {
            return Err(over(DISCLOSURE_LIMIT));
        }
        let bytes = decode(disclosure, DISCLOSURE_LIMIT)?;
        disclosed.push(read_disclosure(&bytes).map_err(nested)?);
    }
    Ok(Delivery {
        version,
        kind,
        receipt_id: receipt_id.to_owned(),
        request_id: text(REQUEST_ID).map(str::to_owned),
        slots,
        presentation: presentation.to_owned(),
        disclosed,
    })
}
