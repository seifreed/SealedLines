//! Lo que las pruebas miran de un expediente de lectura y producción no
//! necesita. Solo existe con la característica `testing`.
use super::{VerifiedDelivery, VerifiedInitial, ViewerCase};
use crate::{
    document::{read_compact, read_delivery, read_receipt},
    format,
    test_support::FormatVersion,
};

/// Versión de formato que declara el recibo de una entrega ya verificada.
/// `delivery` es el JWS compacto de la entrega; el recibo viaja en su
/// presentación. Lo verificado se lee siempre: si no se leyera, la versión
/// sería cero, que no es ninguna.
fn receipt_version(delivery: &str) -> u8 {
    let declared = || {
        let (_, payload) = read_compact(delivery).ok()?;
        let delivery = read_delivery(&payload).ok()?;
        let (_, payload) =
            read_compact(format::presentation_receipt(&delivery.presentation)).ok()?;
        Some(read_receipt(&payload).ok()?.version)
    };
    declared().unwrap_or_default()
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
