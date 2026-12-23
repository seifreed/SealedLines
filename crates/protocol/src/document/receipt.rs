//! Recibo: una posición por mensaje, cada una con el resumen de su revelación.
use super::{Rejection, because, decode_exact};
use crate::{Error, limits::DIGEST_BYTES};
use serde_json::Value;
use std::collections::HashSet;

/// Declaraciones del recibo que no son posiciones.
const FIXED_CLAIMS: usize = 4;

pub(super) fn validate(value: &Value) -> Result<(), Rejection> {
    let n = value["n"].as_u64().ok_or(Error::Format)?;
    let expected = usize::try_from(n)
        .ok()
        .and_then(|positions| positions.checked_add(FIXED_CLAIMS));
    if Some(value.as_object().ok_or(Error::Format)?.len()) != expected {
        return Err(because("claim_count", Error::Profile));
    }
    let mut digests = HashSet::new();
    for slot in 1..=n {
        let digest = value[format!("m{slot:03}")]["_sd"][0]
            .as_str()
            .ok_or(because("digest", Error::Profile))?;
        decode_exact(digest, DIGEST_BYTES)?;
        if !digests.insert(digest) {
            return Err(because("digest", Error::Profile));
        }
    }
    Ok(())
}
