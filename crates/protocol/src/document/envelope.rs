//! Sobre: lo que viaja en un archivo `.slines` o en una serie de códigos.
use super::{Rejection, compact::read_compact, decode_exact, nested, over};
use crate::{
    Error, Operation,
    limits::{COORDINATE_BYTES, DIGEST_BYTES, REQUEST_LIMIT},
};
use serde_json::Value;

/// Una petición tiene un límite propio, menor que el del sobre.
pub(super) fn check_request_size(value: &Value, size: usize) -> Result<(), Rejection> {
    let kind = value.get("kind").and_then(Value::as_str);
    if kind.and_then(Operation::parse) == Some(Operation::Request) && size > REQUEST_LIMIT {
        return Err(over(REQUEST_LIMIT));
    }
    Ok(())
}

pub(super) fn validate(value: &Value) -> Result<(), Rejection> {
    if let Some(key) = value.get("key") {
        decode_exact(key["x"].as_str().ok_or(Error::Format)?, COORDINATE_BYTES)?;
        decode_exact(key["y"].as_str().ok_or(Error::Format)?, COORDINATE_BYTES)?;
    }
    if let Some(delivery) = value.get("delivery") {
        read_compact(delivery.as_str().ok_or(Error::Format)?).map_err(nested)?;
    }
    if let Some(id) = value.get("receiptId") {
        decode_exact(id.as_str().ok_or(Error::Format)?, DIGEST_BYTES)?;
    }
    Ok(())
}
