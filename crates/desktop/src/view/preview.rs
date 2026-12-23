//! Vista de consentimiento: lo que se revisa antes de aprobar una salida o
//! aceptar una entrada.
use super::line::{Exposure, Line, reveal};
use sealedlines_protocol::{Operation, SourceCase, SourcePreview, VisibleLine};
use serde::Serialize;

/// Para qué se revisa una salida o una entrada antes de confirmarla.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Purpose {
    /// Entrega inicial de la fuente.
    Initial,
    /// Ampliación que la fuente decide conceder.
    Grant,
    /// Entrega o ampliación recibida por el lector.
    Delivery,
    /// Salida ya reservada que se exporta otra vez.
    Retry,
}
impl Purpose {
    /// Palabra fija para el diagnóstico: la misma que recibe la interfaz.
    pub(crate) fn token(self) -> &'static str {
        match self {
            Self::Initial => Operation::Initial.as_str(),
            Self::Grant => Operation::Grant.as_str(),
            Self::Delivery => "delivery",
            Self::Retry => "retry",
        }
    }
}

/// Lo que la persona revisa antes de aprobar una salida o aceptar una entrada.
#[derive(Clone, Serialize)]
pub struct PreviewView {
    pub exposure: Option<Exposure>,
    pub id: String,
    pub purpose: Purpose,
    pub receipt_id: String,
    pub label: Option<String>,
    pub lines: Vec<Line>,
    pub cumulative: Vec<Line>,
    pub positions: Vec<u16>,
    pub all_visible: bool,
    pub previously_denied: bool,
}
impl PreviewView {
    /// Lo que la fuente está a punto de entregar y lo que quedaría a la vista.
    pub(crate) fn of_source(
        source: &SourceCase,
        preview: &SourcePreview,
        purpose: Purpose,
    ) -> Self {
        let cumulative = reveal(source.private_lines(), |position| {
            preview.cumulative().contains(&position)
        });
        Self {
            exposure: Some(Exposure::from_lines(&cumulative)),
            id: String::new(),
            purpose,
            receipt_id: source.receipt_id().into(),
            label: Some(source.recipient_label().into()),
            lines: preview.output().iter().cloned().map(Line::from).collect(),
            cumulative,
            positions: preview
                .output()
                .iter()
                .filter_map(|l| match l {
                    VisibleLine::Revealed { position, .. } => Some(*position),
                    VisibleLine::Private { .. } => None,
                })
                .collect(),
            all_visible: preview.all_visible(),
            previously_denied: preview.previously_denied(),
        }
    }
    /// Entrega o ampliación recibida, antes de aceptarla: solo sus posiciones.
    pub(crate) fn of_delivery(receipt_id: String, positions: Vec<u16>) -> Self {
        Self {
            exposure: None,
            id: String::new(),
            purpose: Purpose::Delivery,
            receipt_id,
            label: None,
            lines: Vec::new(),
            cumulative: Vec::new(),
            positions,
            all_visible: false,
            previously_denied: false,
        }
    }
    /// Salida ya reservada que se va a exportar otra vez.
    pub(crate) fn of_retry(receipt_id: String, positions: Vec<u16>, lines: Vec<Line>) -> Self {
        Self {
            exposure: None,
            id: String::new(),
            purpose: Purpose::Retry,
            receipt_id,
            label: None,
            cumulative: lines.clone(),
            lines,
            positions,
            all_visible: false,
            previously_denied: false,
        }
    }
}
