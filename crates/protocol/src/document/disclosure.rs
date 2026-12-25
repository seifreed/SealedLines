//! Revelación de una línea: sal, posición y mensaje.
use super::{Rejection, because, decode, over};
use crate::{
    Error,
    format::{self, DISCLOSURE_LINE, DISCLOSURE_SALT},
    limits::{SALT_MAX_BYTES, SALT_MIN_BYTES, TEXT_LIMIT},
};
use serde_json::Value;

/// Reglas de una revelación que el esquema no expresa.
pub(super) fn validate(value: &Value) -> Result<(), Rejection> {
    let salt = decode(
        value
            .get(DISCLOSURE_SALT)
            .and_then(Value::as_str)
            .ok_or(Error::Format)?,
        SALT_MAX_BYTES,
        None,
    )?;
    if salt.len() < SALT_MIN_BYTES {
        return Err(because("salt", Error::Profile));
    }
    let (_, text) = value
        .get(DISCLOSURE_LINE)
        .and_then(format::line)
        .ok_or(Error::Format)?;
    if text.len() > TEXT_LIMIT {
        return Err(over(TEXT_LIMIT));
    }
    if text.trim().is_empty() || text.contains(['\0', '\r']) {
        return Err(because("text", Error::Profile));
    }
    Ok(())
}
