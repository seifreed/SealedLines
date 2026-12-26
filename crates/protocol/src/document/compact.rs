//! Serialización compacta de JWS: cabecera, contenido y firma.
use super::{
    Document, LOG_TARGET, Rejection, because, decode, decode_exact, nested, over, read_document,
};
use crate::{
    Error,
    format::COMPACT_SEPARATOR,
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

/// Segmentos de un JWS compacto: cabecera, contenido y firma.
const SEGMENTS: usize = 3;

/// Los tres segmentos de un JWS compacto, tal como están escritos. Ni uno
/// menos ni uno más: lo que sobra no se ignora.
///
/// Se pide un trozo más de los que caben y ninguno más: con cuatro ya se
/// sabe que sobra, y lo que se reserva para decidirlo no crece con el
/// número de separadores que traiga el texto.
pub(super) fn segments(compact: &str) -> Result<[&str; SEGMENTS], Rejection> {
    let parts: Vec<&str> = compact.splitn(SEGMENTS + 1, COMPACT_SEPARATOR).collect();
    parts
        .try_into()
        .map_err(|_| because("segments", Error::Format))
}

fn compact_inner(compact: &str) -> Result<(Value, Vec<u8>), Rejection> {
    if compact.len() > DELIVERY_LIMIT {
        return Err(over(DELIVERY_LIMIT));
    }
    let [header, payload, signature] = segments(compact)?;
    if header.len() > ENCODED_HEADER_LIMIT {
        return Err(over(ENCODED_HEADER_LIMIT));
    }
    let header = decode(header, HEADER_LIMIT)?;
    let header = read_document(Document::Header, &header).map_err(nested)?;
    let payload = decode(payload, DELIVERY_LIMIT)?;
    decode_exact::<SIGNATURE_BYTES>(signature)?;
    Ok((header, payload))
}
