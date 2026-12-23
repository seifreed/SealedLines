//! Proyecciones que recibe la interfaz. `View` es el contrato de salida IPC:
//! solo lleva lo que la pantalla puede enseñar.
use super::action::DesktopMode;
use sealedlines_protocol::{
    Comparison, FrozenLine, Operation, SourceCase, SourcePreview, TEXT_LIMIT, ViewerCase,
    VisibleLine,
    codes::Matrix,
    transcript::{Record, Warning},
};
use serde::Serialize;

/// Centésimas de punto porcentual en una unidad, y centésimas en un punto.
const HUNDREDTHS_PER_UNIT: usize = 10_000;
const HUNDREDTHS_PER_POINT: usize = 100;

/// Una posición del recibo tal como la pinta la interfaz.
#[derive(Clone, Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Line {
    Private {
        position: u16,
    },
    Revealed {
        position: u16,
        alias: String,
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
pub(super) fn reveal(rows: &[FrozenLine], shown: impl Fn(u16) -> bool) -> Vec<Line> {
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
pub(super) fn private_lines(rows: &[FrozenLine]) -> Vec<Line> {
    reveal(rows, |_| true)
}
/// Lo que el lector tiene a la vista de su expediente.
pub(super) fn visible_lines(viewer: &ViewerCase) -> Vec<Line> {
    viewer.visible_lines().into_iter().map(Line::from).collect()
}
/// Un expediente en la lista del almacén.
#[derive(Clone, Serialize)]
pub struct CaseSummary {
    pub id: String,
    pub label: String,
}
/// Un registro de la conversación importada en la pantalla de revisión.
#[derive(Clone, Serialize)]
pub struct ReviewRow {
    pub record: usize,
    pub first_line: usize,
    pub last_line: usize,
    pub header: String,
    pub label: Option<String>,
    pub text: String,
    pub barrier: bool,
    pub warnings: Vec<String>,
    pub truncated: bool,
}
impl ReviewRow {
    /// Fila de revisión del registro `index` (desde 0), con el texto acotado.
    pub(super) fn of(index: usize, record: &Record) -> Self {
        Self {
            record: index + 1,
            first_line: record.first_line,
            last_line: record.last_line,
            header: record.header.clone(),
            label: record.label.clone(),
            text: record.text.chars().take(TEXT_LIMIT).collect(),
            truncated: record.text.chars().nth(TEXT_LIMIT).is_some(),
            barrier: record.is_barrier(),
            warnings: record.warnings.iter().map(warning).collect(),
        }
    }
}
/// Un expediente abierto, de la fuente o del lector.
#[derive(Clone, Serialize)]
pub struct CaseView {
    pub receipt_id: String,
    pub label: Option<String>,
    pub lines: Vec<Line>,
    pub authorized: Vec<u16>,
    pub comparison: Option<String>,
    pub requests: Vec<(u16, String)>,
    pub operations: Vec<(String, bool)>,
    pub new_positions: Vec<u16>,
}
impl CaseView {
    /// Expediente de la fuente: todo el tramo y lo ya autorizado.
    pub(super) fn of_source(
        id: String,
        source: &SourceCase,
        operations: Vec<(String, bool)>,
    ) -> Self {
        Self {
            receipt_id: id,
            label: Some(source.recipient_label().into()),
            new_positions: Vec::new(),
            lines: private_lines(source.private_lines()),
            authorized: source.authorized(),
            comparison: None,
            requests: Vec::new(),
            operations,
        }
    }
    /// Expediente del lector: lo recibido, el cotejo y sus peticiones.
    pub(super) fn of_viewer(
        id: String,
        viewer: &ViewerCase,
        operations: Vec<(String, bool)>,
    ) -> Self {
        Self {
            receipt_id: id,
            label: None,
            new_positions: Vec::new(),
            lines: visible_lines(viewer),
            authorized: Vec::new(),
            comparison: Some(
                match viewer.comparison() {
                    Comparison::Pending => "pendiente",
                    Comparison::Matched => "cotejado",
                    Comparison::Mismatch => "discrepancia",
                }
                .into(),
            ),
            requests: viewer.request_states(),
            operations,
        }
    }
}
/// Cuánto del tramo quedaría compartido y cuánto privado.
#[derive(Clone, Serialize)]
pub struct Exposure {
    pub total: usize,
    pub shared: usize,
    pub private: usize,
    pub private_percent: String,
}
impl Exposure {
    pub(super) fn from_lines(lines: &[Line]) -> Self {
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
            private_percent: format!(
                "{},{:02}",
                hundredths / HUNDREDTHS_PER_POINT,
                hundredths % HUNDREDTHS_PER_POINT
            ),
        }
    }
}
/// Lo que la persona revisa antes de aprobar una salida o aceptar una entrada.
#[derive(Clone, Serialize)]
pub struct PreviewView {
    pub exposure: Option<Exposure>,
    pub id: String,
    pub purpose: String,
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
    pub(super) fn of_source(
        source: &SourceCase,
        preview: &SourcePreview,
        purpose: Operation,
    ) -> Self {
        let cumulative = reveal(source.private_lines(), |position| {
            preview.cumulative().contains(&position)
        });
        Self {
            exposure: Some(Exposure::from_lines(&cumulative)),
            id: String::new(),
            purpose: purpose.as_str().into(),
            receipt_id: source.receipt_id().into(),
            label: Some(source.recipient_label().into()),
            lines: preview.output().iter().cloned().map(Line::from).collect(),
            cumulative,
            positions: preview
                .output()
                .iter()
                .filter_map(|l| match l {
                    VisibleLine::Revealed { position, .. } => Some(*position),
                    _ => None,
                })
                .collect(),
            all_visible: preview.all_visible(),
            previously_denied: preview.previously_denied(),
        }
    }
    /// Entrega o ampliación recibida, antes de aceptarla: solo sus posiciones.
    pub(super) fn of_delivery(receipt_id: String, positions: Vec<u16>) -> Self {
        Self {
            exposure: None,
            id: String::new(),
            purpose: "delivery".into(),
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
    pub(super) fn of_retry(receipt_id: String, positions: Vec<u16>, lines: Vec<Line>) -> Self {
        Self {
            exposure: None,
            id: String::new(),
            purpose: "retry".into(),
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
/// Pantalla que la interfaz debe mostrar, con sus datos.
#[derive(Clone, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Screen {
    Home {},
    Unlock {
        exists: bool,
    },
    Cases {
        page: usize,
        cases: Vec<CaseSummary>,
    },
    Import {
        page: usize,
        total: usize,
        /// Fuente detectada: `android`, `ios` o `telegram`.
        profile: &'static str,
        /// Orden de fecha en uso: `day_month`, `month_day` o `year_first`.
        date_order: Option<&'static str>,
        date_by_person: bool,
        /// Dos primeros campos de una fecha del archivo si hay que preguntar.
        date_question: Option<(u16, u16)>,
        rows: Vec<ReviewRow>,
    },
    Range {
        lines: Vec<Line>,
        warnings: Vec<String>,
    },
    Draft {
        lines: Vec<Line>,
    },
    Case {
        case: CaseView,
    },
    Preview {
        preview: PreviewView,
    },
    /// Una salida ya reservada, como códigos para la cámara del otro equipo.
    Codes {
        kind: String,
        bytes: usize,
        frames: Vec<Matrix>,
    },
    /// Lector con cámara abierto: tramas distintas leídas y total anunciado.
    Scan {
        received: usize,
        total: usize,
    },
    Demo {
        stage: u8,
        lines: Vec<Line>,
        receipt_id: String,
        files: Option<Vec<String>>,
        exposure: Exposure,
    },
}
/// Proyección completa que recibe la interfaz tras cada acción.
#[derive(Clone, Serialize)]
pub struct View {
    pub mode: Option<DesktopMode>,
    pub locked: bool,
    pub screen: Screen,
    pub message: String,
    pub error: Option<String>,
    /// Código estable del fallo, para que la interfaz elija la ayuda.
    pub error_code: Option<&'static str>,
}
/// Texto visible de un aviso del importador.
pub(super) fn warning(w: &Warning) -> String {
    match w {
        Warning::Continuation => "Mensaje con continuaciones: revisa sus límites",
        Warning::AmbiguousDate => "Fecha ambigua: el orden de día y mes lo has indicado tú",
        Warning::ClockBackwards => "La hora retrocede: se conserva el orden del TXT",
        Warning::MultipleDelimiters => "Varios delimitadores: confirma dónde comienza el cuerpo",
        Warning::Invisible => "Hay caracteres invisibles o bidireccionales",
        Warning::SimilarLabels => "Hay etiquetas parecidas: no se fusionan participantes",
        Warning::Edited => "Mensaje editado: se conserva el texto exportado, con su marca",
        Warning::Forwarded => "Mensaje reenviado: el alias es de quien lo reenvió",
    }
    .into()
}
