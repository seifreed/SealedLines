//! Emisión v2 con el desplazamiento decidido, fuera de producción, donde
//! siempre se sortea. Solo existe con la característica `testing`: de aquí
//! salen los ejemplos congelados de la v2 y las pruebas que comprueban el
//! reparto en un desplazamiento concreto.
use super::{
    SourceCase,
    issue::{IssueStep, issuance_failed},
};
use crate::{Entropy, Error, FrozenLine};

/// Emite un recibo v2 con el tramo tras `offset` posiciones de relleno, que
/// deben caber en lo que sobra del cubo: no se recorta ni se ajusta.
pub(crate) fn issue(
    lines: Vec<FrozenLine>,
    label: String,
    offset: u16,
    entropy: &mut dyn Entropy,
) -> Result<SourceCase, Error> {
    SourceCase::issue_v2(lines, label, entropy, |slack, _| {
        if offset > slack {
            return Err(issuance_failed(IssueStep::Offset));
        }
        Ok(offset)
    })
}
