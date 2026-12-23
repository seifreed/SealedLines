//! Copia alterada de una entrega: material de ensayo para enseñar que el
//! verificador rechaza lo que se cambia después de firmar. No firma nada.
use super::{
    DeliveryClaims, Document, Envelope,
    compact::read_compact,
    envelope::{replace_delivery, replace_presentation},
    read_document,
};
use crate::{Error, format};
use base64::{Engine, prelude::BASE64_URL_SAFE_NO_PAD};
use serde_json::Value;

/// Texto que sustituye al mensaje divulgado.
const ALTERED_TEXT: &str = "Texto ficticio cambiado después de firmar";
/// Separador de las partes de un JWS compacto y de una presentación SD-JWT.
const COMPACT_SEPARATOR: char = '.';
const PRESENTATION_SEPARATOR: char = '~';

/// Devuelve la entrega de `bytes` con el texto de su primera revelación
/// cambiado y la firma original intacta: una copia que ningún verificador
/// debe aceptar. Solo tiene sentido con material ficticio.
pub fn altered_copy(bytes: &[u8]) -> Result<Vec<u8>, Error> {
    let envelope = Envelope::read(bytes)?;
    let delivery = envelope.delivery().ok_or(Error::Format)?;
    let (_, payload) = read_compact(delivery)?;
    let mut claims = read_document(Document::Delivery, &payload)?;
    let altered = DeliveryClaims(&claims)
        .presentation()
        .ok_or(Error::Format)
        .and_then(altered_presentation)?;
    replace_presentation(&mut claims, altered);
    let mut parts = delivery.split(COMPACT_SEPARATOR);
    let (Some(header), Some(_), Some(signature)) = (parts.next(), parts.next(), parts.next())
    else {
        return Err(Error::Format);
    };
    let payload = encode(&claims)?;
    let compact = [header, payload.as_str(), signature].join(&COMPACT_SEPARATOR.to_string());
    serde_json::to_vec(&replace_delivery(envelope.value(), compact)).map_err(|_| Error::Format)
}

/// La presentación con el texto de su primera revelación cambiado.
fn altered_presentation(presentation: &str) -> Result<String, Error> {
    let mut parts = presentation.split(PRESENTATION_SEPARATOR);
    let receipt = parts.next().ok_or(Error::Format)?;
    let first = parts
        .next()
        .filter(|part| !part.is_empty())
        .ok_or(Error::Format)?;
    let decoded = BASE64_URL_SAFE_NO_PAD
        .decode(first)
        .map_err(|_| Error::Format)?;
    let mut disclosure: Value = serde_json::from_slice(&decoded).map_err(|_| Error::Format)?;
    let text = disclosure
        .get_mut(DISCLOSED_LINE)
        .and_then(|line| line.get_mut(format::LINE_TEXT))
        .ok_or(Error::Format)?;
    *text = ALTERED_TEXT.into();
    let mut altered = vec![receipt.to_owned(), encode(&disclosure)?];
    altered.extend(parts.map(str::to_owned));
    Ok(altered.join(&PRESENTATION_SEPARATOR.to_string()))
}

/// Elemento de una revelación que lleva el mensaje.
const DISCLOSED_LINE: usize = 2;

/// JSON en base64url sin relleno, como viaja dentro de un JWS.
fn encode(value: &Value) -> Result<String, Error> {
    serde_json::to_vec(value)
        .map(|bytes| BASE64_URL_SAFE_NO_PAD.encode(bytes))
        .map_err(|_| Error::Format)
}
