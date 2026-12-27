//! Revelación de una línea: sal, posición y mensaje.
use super::{Rejection, because, decode, over};
use crate::{
    Error, FrozenLine,
    format::{self, DISCLOSURE_LINE, DISCLOSURE_NAME, DISCLOSURE_SALT},
    limits::{SALT_MAX_BYTES, TEXT_LIMIT},
    line::text_shows,
};
use serde_json::Value;

/// Revelación de una entrega, con estructura válida: la posición que nombra,
/// su mensaje y la sal con la que se resumió.
pub(crate) struct Disclosed {
    /// Sal, en base64url, tal como viaja.
    pub(crate) salt: String,
    /// Posición del recibo que nombra.
    pub(crate) position: u16,
    /// Mensaje que revela.
    pub(crate) line: FrozenLine,
}

/// Lee una revelación, con las reglas que el esquema no expresa. El tamaño
/// de la sal ya lo acota el esquema, en caracteres de un alfabeto de un byte:
/// aquí solo se exige que sea base64url canónico.
pub(super) fn read(value: &Value) -> Result<Disclosed, Rejection> {
    let salt = value
        .get(DISCLOSURE_SALT)
        .and_then(Value::as_str)
        .ok_or(Error::Format)?;
    decode(salt, SALT_MAX_BYTES)?;
    let position = value
        .get(DISCLOSURE_NAME)
        .and_then(Value::as_str)
        .and_then(format::claim_position)
        .ok_or(Error::Format)?;
    let (alias, text) = value
        .get(DISCLOSURE_LINE)
        .and_then(format::line)
        .ok_or(Error::Format)?;
    if text.len() > TEXT_LIMIT {
        return Err(over(TEXT_LIMIT));
    }
    if !text_shows(text) {
        return Err(because("text", Error::Profile));
    }
    let line = FrozenLine {
        alias: alias.into(),
        text: text.into(),
    };
    Ok(Disclosed {
        salt: salt.into(),
        position,
        line,
    })
}
