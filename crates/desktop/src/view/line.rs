//! Líneas de un recibo tal como las pinta la interfaz, y cuánto exponen.
use sealedlines_protocol::{FrozenLine, ViewerCase, VisibleLine};
use serde::Serialize;

/// Centésimas de punto porcentual en una unidad, y centésimas en un punto.
const HUNDREDTHS_PER_UNIT: usize = 10_000;
const HUNDREDTHS_PER_POINT: usize = 100;

/// Una posición del recibo tal como la pinta la interfaz.
#[derive(Clone, Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Line {
    /// Posición sin revelar.
    Private {
        /// Posición en el recibo.
        position: u16,
    },
    /// Posición revelada.
    Revealed {
        /// Posición en el recibo.
        position: u16,
        /// Alias del participante.
        alias: String,
        /// Texto del mensaje.
        text: String,
    },
}
impl From<VisibleLine> for Line {
    fn from(line: VisibleLine) -> Self {
        match line {
            VisibleLine::Private { position } => Self::Private { position },
            VisibleLine::Revealed {
                position,
                alias,
                text,
            } => Self::Revealed {
                position,
                alias,
                text,
            },
        }
    }
}
/// Posición visible de una línea: su número de orden, empezando en 1. Un
/// tramo nunca supera `LINE_LIMIT`, así que siempre cabe.
fn position(index: usize) -> u16 {
    u16::try_from(index + 1).unwrap_or(u16::MAX)
}
/// Las líneas de la fuente tal como las vería quien solo conoce `shown`.
pub(crate) fn reveal(rows: &[FrozenLine], shown: impl Fn(u16) -> bool) -> Vec<Line> {
    rows.iter()
        .enumerate()
        .map(|(index, row)| {
            let position = position(index);
            if shown(position) {
                Line::Revealed {
                    position,
                    alias: row.alias.clone(),
                    text: row.text.clone(),
                }
            } else {
                Line::Private { position }
            }
        })
        .collect()
}
/// Todas las líneas, a la vista de su dueño.
pub(crate) fn private_lines(rows: &[FrozenLine]) -> Vec<Line> {
    reveal(rows, |_| true)
}
/// Lo que el lector tiene a la vista de su expediente.
pub(crate) fn visible_lines(viewer: &ViewerCase) -> Vec<Line> {
    viewer.visible_lines().into_iter().map(Line::from).collect()
}

/// Cuánto del tramo quedaría compartido y cuánto privado.
#[derive(Clone, Serialize)]
pub struct Exposure {
    /// Posiciones del tramo.
    pub total: usize,
    /// Posiciones a la vista.
    pub shared: usize,
    /// Posiciones privadas.
    pub private: usize,
    /// Porcentaje privado, ya formateado.
    pub private_percent: String,
    /// Fechas de cabecera del archivo original que quedan compartidas.
    pub dates_shared: usize,
    /// Nombres de cabecera del archivo original que quedan compartidos.
    pub names_shared: usize,
}
impl Exposure {
    pub(crate) fn from_lines(lines: &[Line]) -> Self {
        let total = lines.len();
        let private = lines
            .iter()
            .filter(|l| matches!(l, Line::Private { .. }))
            .count();
        let hundredths = (private * HUNDREDTHS_PER_UNIT + total / 2)
            .checked_div(total)
            .unwrap_or(0);
        let shared = total - private;
        Self {
            total,
            shared,
            private,
            // Lo que cada posición a la vista conserva de su cabecera.
            dates_shared: shared * FrozenLine::HEADER_DATES,
            names_shared: shared * FrozenLine::HEADER_NAMES,
            private_percent: format!(
                "{},{:02}",
                hundredths / HUNDREDTHS_PER_POINT,
                hundredths % HUNDREDTHS_PER_POINT
            ),
        }
    }
}
