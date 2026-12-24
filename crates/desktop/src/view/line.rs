//! Líneas de un recibo tal como las pinta la interfaz, y cuánto exponen.
use super::segment::Segment;
use sealedlines_protocol::{FrozenLine, ViewerCase, VisibleLine};
use serde::Serialize;

/// Centésimas de punto porcentual en una unidad.
const HUNDREDTHS_PER_UNIT: usize = 10_000;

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
        /// Alias del participante, con los caracteres invisibles señalados.
        alias: Vec<Segment>,
        /// Texto del mensaje, con los caracteres invisibles señalados.
        text: Vec<Segment>,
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
                alias: Segment::split(&alias),
                text: Segment::split(&text),
            },
        }
    }
}
/// Número de orden de una línea de un borrador, empezando en 1. Un
/// tramo nunca supera `LINE_LIMIT`, así que siempre cabe.
fn position(index: usize) -> u16 {
    u16::try_from(index + 1).unwrap_or(u16::MAX)
}
/// Un tramo aún sin recibo, a la vista de su dueño: cada mensaje con su
/// número de orden. Las posiciones del recibo no existen hasta que se emite.
pub(crate) fn private_lines(rows: &[FrozenLine]) -> Vec<Line> {
    rows.iter()
        .enumerate()
        .map(|(index, row)| Line::Revealed {
            position: position(index),
            alias: Segment::split(&row.alias),
            text: Segment::split(&row.text),
        })
        .collect()
}
/// Líneas que el dominio ya entrega con su posición del recibo y con lo que
/// se enseña decidido.
pub(crate) fn shown_lines(lines: Vec<VisibleLine>) -> Vec<Line> {
    lines.into_iter().map(Line::from).collect()
}
/// Posiciones que `lines` enseña.
pub(crate) fn revealed_positions(lines: &[Line]) -> Vec<u16> {
    lines
        .iter()
        .filter_map(|line| match line {
            Line::Revealed { position, .. } => Some(*position),
            Line::Private { .. } => None,
        })
        .collect()
}
/// Lo que el lector tiene a la vista de su expediente.
pub(crate) fn visible_lines(viewer: &ViewerCase) -> Vec<Line> {
    shown_lines(viewer.visible_lines())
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
    /// Parte privada del tramo, en centésimas de punto porcentual: 6667 es
    /// el 66,67 %. La interfaz la escribe con el signo decimal de su idioma.
    pub private_hundredths: usize,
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
        Self {
            total,
            shared: total - private,
            private,
            private_hundredths: hundredths,
        }
    }
}
