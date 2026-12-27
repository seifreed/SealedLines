//! Copia alterada de una entrega: material de ensayo para enseñar que el
//! verificador rechaza lo que se cambia después de firmar. No firma nada.
use super::{Disclosed, Envelope, answer_request, delivery_claims, delivery_envelope};
use crate::{
    Error,
    format::{self, COMPACT_SEPARATOR, PRESENTATION_SEPARATOR},
};
use base64::{Engine, prelude::BASE64_URL_SAFE_NO_PAD};
use serde_json::{Value, json};

/// Signo que se añade a cada mensaje divulgado. No es una frase: el dominio
/// no redacta nada, y cualquier cambio, por pequeño que sea, basta.
const ALTERATION: char = '!';
/// Segmento de un JWS compacto que lleva el contenido firmado: el segundo.
const PAYLOAD_SEGMENT: usize = 1;

/// Devuelve la entrega de `bytes` con un signo añadido al texto de cada una
/// de sus revelaciones y la firma original intacta: una copia que ningún
/// verificador debe aceptar. Solo tiene sentido con material ficticio.
///
/// Vive en el dominio, y no junto al ejemplo que lo usa, porque rehacer un
/// JWS sin firmarlo exige las piezas del formato, que no se publican. Parte
/// de la entrega ya leída con su tipo: no vuelve a interpretar nada.
pub fn altered_copy(bytes: &[u8]) -> Result<Vec<u8>, Error> {
    let envelope = Envelope::read(bytes)?;
    // Una petición no lleva entrega que alterar.
    let signed = envelope.signed().ok_or(Error::Format)?;
    let delivery = signed.payload()?;
    let receipt = format::presentation_receipt(&delivery.presentation);
    let altered: String = std::iter::once(receipt.to_owned())
        .chain(delivery.disclosed.iter().map(altered_disclosure))
        .map(|part| format!("{part}{PRESENTATION_SEPARATOR}"))
        .collect();
    let mut claims = delivery_claims(
        delivery.version,
        delivery.kind.operation(),
        &delivery.receipt_id,
        &delivery.slots,
        &altered,
    );
    if let Some(request_id) = &delivery.request_id {
        answer_request(&mut claims, request_id);
    }
    // El mismo JWS, con su cabecera y su firma, y el otro contenido.
    let payload = encode(&claims);
    let segments: Vec<&str> = signed
        .compact
        .split(COMPACT_SEPARATOR)
        .enumerate()
        .map(|(segment, written)| {
            if segment == PAYLOAD_SEGMENT {
                payload.as_str()
            } else {
                written
            }
        })
        .collect();
    let compact = segments.join(&COMPACT_SEPARATOR.to_string());
    // El mismo sobre, con su versión, su clase y su clave, y la otra entrega.
    let copy = delivery_envelope(
        signed.version,
        signed.kind.operation(),
        &compact,
        envelope.key(),
    );
    Ok(copy.to_string().into_bytes())
}

/// La revelación con su misma sal y su misma posición, y el texto cambiado.
fn altered_disclosure(disclosed: &Disclosed) -> String {
    let text = format!("{}{ALTERATION}", disclosed.line.text);
    let line = json!({format::LINE_ALIAS: disclosed.line.alias, format::LINE_TEXT: text});
    encode(&json!([
        disclosed.salt,
        format::claim_name(disclosed.position),
        line
    ]))
}

/// JSON en base64url sin relleno, como viaja dentro de un JWS.
fn encode(value: &Value) -> String {
    BASE64_URL_SAFE_NO_PAD.encode(value.to_string())
}
