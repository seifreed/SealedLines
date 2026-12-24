//! Lo que las pruebas miran de un expediente de lectura y producción no
//! necesita. Solo existe con la característica `testing`.
use super::{VerifiedDelivery, VerifiedInitial, ViewerCase};
use crate::{
    document::{DeliveryClaims, read_compact},
    format,
    limits::{FIRST_FORMAT_VERSION, PADDED_FORMAT_VERSION},
    test_support::FormatVersion,
};
use serde_json::Value;

/// Separador entre el recibo y las revelaciones de una presentación SD-JWT.
const PRESENTATION_SEPARATOR: char = '~';

/// Contenido firmado de un JWS compacto que ya se verificó.
fn signed(compact: &str) -> Option<Value> {
    let (_, payload) = read_compact(compact).ok()?;
    serde_json::from_slice(&payload).ok()
}

/// Versión de formato que declara el recibo de una entrega ya verificada:
/// la segunda si lo dice, la primera en cualquier otro caso. `delivery` es
/// el JWS compacto de la entrega; el recibo viaja en su presentación.
fn receipt_version(delivery: &str) -> u8 {
    let declared = signed(delivery)
        .and_then(|delivery| {
            let claims = DeliveryClaims(&delivery);
            signed(
                claims
                    .presentation()?
                    .split(PRESENTATION_SEPARATOR)
                    .next()?,
            )
        })
        .and_then(|receipt| receipt.get(format::VERSION).and_then(format::version));
    if declared == Some(PADDED_FORMAT_VERSION) {
        PADDED_FORMAT_VERSION
    } else {
        FIRST_FORMAT_VERSION
    }
}

impl FormatVersion for VerifiedDelivery {
    fn format_version(&self) -> u8 {
        receipt_version(&self.outer)
    }
}

impl FormatVersion for VerifiedInitial {
    fn format_version(&self) -> u8 {
        self.delivery.format_version()
    }
}

impl FormatVersion for ViewerCase {
    fn format_version(&self) -> u8 {
        receipt_version(&self.initial)
    }
}
