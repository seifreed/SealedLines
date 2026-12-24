//! Serialización compacta de JWS: cabecera, contenido y firma.
use super::{
    Document, LOG_TARGET, Rejection, because, decode, decode_exact, nested, over, read_document,
};
use crate::{
    Error,
    limits::{DELIVERY_LIMIT, ENCODED_HEADER_LIMIT, HEADER_LIMIT, SIGNATURE_BYTES},
};
use serde_json::Value;

/// Separa un JWS sin verificar su firma ni interpretar el contenido como fiable.
pub(crate) fn read_compact(compact: &str) -> Result<(Value, Vec<u8>), Error> {
    compact_inner(compact).map_err(|rejection| {
        if !rejection.logged {
            tracing::debug!(
                target: LOG_TARGET,
                event_name = "document.rejected",
                error_code = rejection.error.code(),
                kind = "compact",
                bytes = compact.len(),
                limit = rejection.limit,
                reason = rejection.reason,
                "Documento rechazado por su estructura"
            );
        }
        rejection.error
    })
}

fn compact_inner(compact: &str) -> Result<(Value, Vec<u8>), Rejection> {
    if compact.len() > DELIVERY_LIMIT {
        return Err(over(DELIVERY_LIMIT));
    }
    let mut parts = compact.split('.');
    let (Some(header), Some(payload), Some(signature), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return Err(because("segments", Error::Format));
    };
    if header.len() > ENCODED_HEADER_LIMIT {
        return Err(over(ENCODED_HEADER_LIMIT));
    }
    let header = decode(header, HEADER_LIMIT, None)?;
    let header = read_document(Document::Header, &header).map_err(nested)?;
    let payload = decode(payload, DELIVERY_LIMIT, None)?;
    decode_exact(signature, SIGNATURE_BYTES)?;
    Ok((header, payload))
}
