//! Revelación de una línea: sal, posición y mensaje.
use super::{Rejection, because, decode, over};
use crate::{
    Error, FrozenLine,
    format::{self, DISCLOSURE_LINE, DISCLOSURE_NAME, DISCLOSURE_SALT},
    limits::{SALT_MAX_BYTES, SALT_MIN_BYTES, TEXT_LIMIT},
};
use serde_json::Value;

/// Lee de una revelación la posición que nombra y su mensaje, con las reglas
/// que el esquema no expresa.
pub(super) fn read(value: &Value) -> Result<(u16, FrozenLine), Rejection> {
    let salt = decode(
        value
            .get(DISCLOSURE_SALT)
            .and_then(Value::as_str)
            .ok_or(Error::Format)?,
        SALT_MAX_BYTES,
    )?;
    if salt.len() < SALT_MIN_BYTES {
        return Err(because("salt", Error::Profile));
    }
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
    if text.trim().is_empty() || text.contains(['\0', '\r']) {
        return Err(because("text", Error::Profile));
    }
    let line = FrozenLine {
        alias: alias.into(),
        text: text.into(),
    };
    Ok((position, line))
}
