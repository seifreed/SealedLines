//! Entrega: recibo firmado y revelaciones de las posiciones compartidas.
use super::{
    Document, Rejection, because, compact::read_compact, decode, decode_exact, nested, over,
    read_document,
};
use crate::{
    Error,
    limits::{DIGEST_BYTES, DISCLOSURE_LIMIT, PRESENTATION_LIMIT, RECEIPT_LIMIT},
};
use serde_json::Value;

pub(super) fn validate(value: &Value) -> Result<(), Rejection> {
    let slots = value["slots"].as_array().ok_or(Error::Format)?;
    if slots.windows(2).any(|s| s[0].as_u64() >= s[1].as_u64()) {
        return Err(because("slot_order", Error::Profile));
    }
    decode_exact(
        value["receiptId"].as_str().ok_or(Error::Format)?,
        DIGEST_BYTES,
    )?;
    let presentation = value["presentation"].as_str().ok_or(Error::Format)?;
    if presentation.len() > PRESENTATION_LIMIT {
        return Err(over(PRESENTATION_LIMIT));
    }
    let mut parts = presentation.split('~');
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
