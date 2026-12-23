//! Proyecciones que recibe la interfaz. `View` es el contrato de salida IPC:
//! solo lleva lo que la pantalla puede enseñar, y cada regla llega decidida.
mod case;
mod import;
mod line;
mod preview;

use super::action::DesktopMode;
use sealedlines_app::phrase::{PHRASE_MAX_BYTES, PHRASE_MIN_CHARS};
use sealedlines_protocol::{LABEL_LIMIT, codes::Matrix};
use serde::Serialize;

pub use case::{CaseView, Comparison, OperationKind, PreviousOption, PreviousStatus, RequestState};
pub(crate) use import::warning;
pub use import::{DateOrder, Profile, ReviewRow};
pub use line::{Exposure, Line};
pub(crate) use line::{private_lines, reveal, visible_lines};
pub use preview::{PreviewView, Purpose};

/// Un expediente en la lista del almacén.
#[derive(Clone, Serialize)]
pub struct CaseSummary {
    pub id: String,
    pub label: String,
}

/// Límites del núcleo que un formulario enseña o aplica mientras se escribe.
/// El núcleo los vuelve a comprobar al recibir la acción.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Limits {
    /// Longitud mínima de una frase de almacén, en caracteres.
    pub phrase_min_chars: usize,
    /// Tamaño máximo de una frase de almacén, en bytes.
    pub phrase_max_bytes: usize,
    /// Longitud máxima del rótulo del destinatario, en caracteres.
    pub label_max_chars: usize,
}
impl Limits {
    /// Los límites vigentes, tomados de las constantes que aplica el núcleo.
    pub const CORE: Self = Self {
        phrase_min_chars: PHRASE_MIN_CHARS,
        phrase_max_bytes: PHRASE_MAX_BYTES,
        label_max_chars: LABEL_LIMIT,
    };
}

/// Por qué no se pudo leer el archivo elegido como conversación.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ImportReason {
    Input,
    Encoding,
    Header,
    Json,
    Size,
    Count,
}

/// Ayuda que la interfaz debe enseñar junto al fallo de una acción.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "topic", rename_all = "lowercase")]
pub enum Help {
    /// Qué archivo se esperaba y cómo exportarlo.
    Import { reason: ImportReason },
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
        /// Hay otra página detrás de esta.
        has_next: bool,
    },
    Import {
        page: usize,
        total: usize,
        profile: Profile,
        date_order: Option<DateOrder>,
        date_by_person: bool,
        /// Dos primeros campos de una fecha del archivo si hay que preguntar.
        date_question: Option<(u16, u16)>,
        rows: Vec<ReviewRow>,
        /// Hay otra página de registros detrás de esta.
        has_next: bool,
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
        kind: OperationKind,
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
        /// Posiciones ya entregadas que la fuente ficticia ve al decidir.
        authorized: Vec<u16>,
        /// Posición que el lector ficticio ha pedido, desde que la pide.
        proposed: Vec<u16>,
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
    /// Código estable del fallo, para el diagnóstico.
    pub error_code: Option<&'static str>,
    /// Ayuda que acompaña al fallo, si el núcleo decide que la merece.
    pub help: Option<Help>,
    pub limits: Limits,
}
