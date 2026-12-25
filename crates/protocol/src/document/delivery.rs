//! Entrega: recibo firmado y revelaciones de las posiciones compartidas.
use super::{
    DeliveryClaims, Document, Rejection, because, compact::read_compact, decode, decode_exact,
    nested, over, read_document,
};
use crate::{
    Error,
    format::PRESENTATION_SEPARATOR,
    limits::{DIGEST_BYTES, DISCLOSURE_LIMIT, PRESENTATION_LIMIT, RECEIPT_LIMIT},
};
use serde_json::Value;

/// Reglas de una entrega que el esquema no expresa.
pub(super) fn validate(value: &Value) -> Result<(), Rejection> {
    let claims = DeliveryClaims(value);
    let slots = claims.slots().ok_or(Error::Format)?;
    if !slots.is_sorted_by(|before, after| before < after) {
        return Err(because("slot_order", Error::Profile));
    }
    decode_exact(claims.receipt_id().ok_or(Error::Format)?, DIGEST_BYTES)?;
    let presentation = claims.presentation().ok_or(Error::Format)?;
    if presentation.len() > PRESENTATION_LIMIT {
        return Err(over(PRESENTATION_LIMIT));
    }
    let mut parts = presentation.split(PRESENTATION_SEPARATOR);
    let receipt = parts.next().ok_or(Error::Format)?;
    if receipt.len() > RECEIPT_LIMIT {
        return Err(over(RECEIPT_LIMIT));
    }
    read_compact(receipt).map_err(nested)?;
    for disclosure in parts.filter(|p| !p.is_empty()) {
        if disclosure.len() > DISCLOSURE_LIMIT {
            return Err(over(DISCLOSURE_LIMIT));
        }
        let bytes = decode(disclosure, DISCLOSURE_LIMIT, None)?;
        read_document(Document::Disclosure, &bytes).map_err(nested)?;
    }
    Ok(())
}
