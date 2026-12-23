//! Revelación de una línea: sal, posición y mensaje.
use super::{Rejection, because, decode, over};
use crate::{
    Error,
    limits::{SALT_MAX_BYTES, SALT_MIN_BYTES, TEXT_LIMIT},
};
use serde_json::Value;

pub(super) fn validate(value: &Value) -> Result<(), Rejection> {
    let salt = decode(
        value[0].as_str().ok_or(Error::Format)?,
        SALT_MAX_BYTES,
        None,
    )?;
    if salt.len() < SALT_MIN_BYTES {
        return Err(because("salt", Error::Profile));
    }
    let text = value[2]["text"].as_str().ok_or(Error::Format)?;
    if text.len() > TEXT_LIMIT {
        return Err(over(TEXT_LIMIT));
    }
    if text.trim().is_empty() || text.contains(['\0', '\r']) {
        return Err(because("text", Error::Profile));
    }
    Ok(())
}
