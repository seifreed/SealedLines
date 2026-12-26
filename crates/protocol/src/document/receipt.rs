//! Recibo: una posición por mensaje, cada una con el resumen de su revelación.
use super::{Rejection, because, decode_exact};
use crate::{Error, format, limits::DIGEST_BYTES};
use serde_json::Value;
use std::collections::HashSet;

/// Declaraciones del recibo que no son posiciones.
const FIXED_CLAIMS: usize = 4;
/// Lista de resúmenes de una posición (RFC 9901).
const DIGESTS: &str = "_sd";

/// Lo que un recibo con estructura válida declara de sí mismo. Quien lo
/// recibe ya no pregunta si lo declara: sin las dos cosas no es un recibo.
pub(crate) struct ReceiptShape {
    /// Versión de formato.
    pub(crate) version: u8,
    /// Número de posiciones.
    pub(crate) total: u16,
}

/// Lee de un recibo lo que declara, con las reglas que el esquema no expresa.
pub(super) fn read(value: &Value) -> Result<ReceiptShape, Rejection> {
    let total = format::receipt_total(value).ok_or(Error::Format)?;
    let version = format::declared_version(value).ok_or(Error::Format)?;
    let expected = usize::from(total).checked_add(FIXED_CLAIMS);
    if Some(value.as_object().ok_or(Error::Format)?.len()) != expected {
        return Err(because("claim_count", Error::Profile));
    }
    let mut digests = HashSet::new();
    for position in 1..=total {
        let digest = value
            .get(format::claim_name(position))
            .and_then(|claim| claim.get(DIGESTS)?.get(0)?.as_str())
            .ok_or(because("digest", Error::Profile))?;
        decode_exact::<DIGEST_BYTES>(digest)?;
        if !digests.insert(digest) {
            return Err(because("digest", Error::Profile));
        }
    }
    Ok(ReceiptShape { version, total })
}
