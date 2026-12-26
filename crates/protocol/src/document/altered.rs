//! Copia alterada de una entrega: material de ensayo para enseñar que el
//! verificador rechaza lo que se cambia después de firmar. No firma nada.
use super::{
    Document, Envelope,
    compact::{read_compact, segments},
    delivery_envelope,
    envelope::{presentation_of, replace_presentation},
    read_document,
};
use crate::{
    Error,
    format::{self, COMPACT_SEPARATOR, DISCLOSURE_LINE, PRESENTATION_SEPARATOR},
};
use base64::{Engine, prelude::BASE64_URL_SAFE_NO_PAD};
use serde_json::Value;

/// Signo que se añade al mensaje divulgado. No es una frase: el dominio no
/// redacta nada, y cualquier cambio, por pequeño que sea, basta.
const ALTERATION: char = '!';

/// Devuelve la entrega de `bytes` con un signo añadido al texto de su
/// primera revelación y la firma original intacta: una copia que ningún
/// verificador debe aceptar. Solo tiene sentido con material ficticio.
///
/// Vive en el dominio, y no junto al ejemplo que lo usa, porque rehacer un
/// JWS sin firmarlo exige las piezas del formato, que no se publican.
pub fn altered_copy(bytes: &[u8]) -> Result<Vec<u8>, Error> {
    let envelope = Envelope::read(bytes)?;
    // Una petición no lleva entrega que alterar.
    let signed = envelope.signed().ok_or(Error::Format)?;
    let (_, payload) = read_compact(signed.compact)?;
    let mut claims = read_document(Document::Delivery, &payload)?;
    let altered = presentation_of(&claims)
        .ok_or(Error::Format)
        .and_then(altered_presentation)?;
    replace_presentation(&mut claims, altered);
    let [header, _, signature] = segments(signed.compact).map_err(|rejection| rejection.error)?;
    let payload = encode(&claims)?;
    let compact = [header, payload.as_str(), signature].join(&COMPACT_SEPARATOR.to_string());
    // El mismo sobre, con su versión, su clase y su clave, y la otra entrega.
    let copy = delivery_envelope(
        signed.version,
        signed.kind.operation(),
        &compact,
        envelope.key(),
    );
    serde_json::to_vec(&copy).map_err(|_| Error::Format)
}

/// La presentación con el texto de su primera revelación cambiado.
pub(super) fn altered_presentation(presentation: &str) -> Result<String, Error> {
    let mut parts = presentation.split(PRESENTATION_SEPARATOR);
    let receipt = parts.next().ok_or(Error::Format)?;
    // Una presentación sin revelaciones deja aquí un texto vacío, que no se
    // descodifica como una: el rechazo es el mismo sin mirarlo aparte.
    let first = parts.next().ok_or(Error::Format)?;
    let decoded = BASE64_URL_SAFE_NO_PAD
        .decode(first)
        .map_err(|_| Error::Format)?;
    let mut disclosure: Value = serde_json::from_slice(&decoded).map_err(|_| Error::Format)?;
    let text = disclosure
        .get_mut(DISCLOSURE_LINE)
        .and_then(|line| line.get_mut(format::LINE_TEXT))
        .ok_or(Error::Format)?;
    let mut changed = text.as_str().ok_or(Error::Format)?.to_owned();
    changed.push(ALTERATION);
    *text = changed.into();
    let mut altered = vec![receipt.to_owned(), encode(&disclosure)?];
    altered.extend(parts.map(str::to_owned));
    Ok(altered.join(&PRESENTATION_SEPARATOR.to_string()))
}

/// JSON en base64url sin relleno, como viaja dentro de un JWS.
fn encode(value: &Value) -> Result<String, Error> {
    serde_json::to_vec(value)
        .map(|bytes| BASE64_URL_SAFE_NO_PAD.encode(bytes))
        .map_err(|_| Error::Format)
}
