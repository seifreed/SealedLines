//! Lo que las pruebas miran de un expediente de lectura y producción no
//! necesita. Solo existe con la característica `testing`.
use super::{VerifiedDelivery, VerifiedInitial, ViewerCase};
use crate::{
    document::read_compact,
    format,
    limits::{FIRST_FORMAT_VERSION, PADDED_FORMAT_VERSION},
    test_support::FormatVersion,
};
use serde_json::Value;

/// Versión de formato que declara un recibo ya verificado: la segunda si lo
/// dice, la primera en cualquier otro caso.
fn receipt_version(compact: &str) -> u8 {
    let declared = read_compact(compact)
        .ok()
        .and_then(|(_, payload)| serde_json::from_slice::<Value>(&payload).ok())
        .and_then(|receipt| receipt.get(format::VERSION).and_then(format::version));
    if declared == Some(PADDED_FORMAT_VERSION) {
        PADDED_FORMAT_VERSION
    } else {
        FIRST_FORMAT_VERSION
    }
}

impl FormatVersion for VerifiedDelivery {
    fn format_version(&self) -> u8 {
        receipt_version(&self.receipt)
    }
}

impl FormatVersion for VerifiedInitial {
    fn format_version(&self) -> u8 {
        self.delivery.format_version()
    }
}

impl FormatVersion for ViewerCase {
    fn format_version(&self) -> u8 {
        receipt_version(&self.receipt)
    }
}
