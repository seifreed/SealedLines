//! Emisión v1, fuera de producción: la aplicación ya no crea expedientes así
//! (decisión 0025). Solo existe con la característica `testing`, para los
//! ejemplos congelados de la v1, la medida y las pruebas que comprueban que
//! los expedientes v1 guardados se siguen abriendo y ampliando.
use super::{SourceCase, issue::Placement};
use crate::{Entropy, Error, FrozenLine, limits::FIRST_FORMAT_VERSION};

/// Emite un recibo v1: una posición por mensaje, numeradas desde 1, sin
/// relleno.
pub(crate) fn issue(
    lines: Vec<FrozenLine>,
    label: String,
    entropy: &mut dyn Entropy,
) -> Result<SourceCase, Error> {
    SourceCase::issue(lines, label, entropy, |count| {
        Ok(Placement {
            version: FIRST_FORMAT_VERSION,
            total: count,
            offset: 0,
        })
    })
}
