//! Proyecciones que recibe la interfaz. `View` es el contrato de salida IPC:
//! solo lleva lo que la pantalla puede enseñar, y cada regla llega decidida.
mod case;
mod codes;
mod import;
mod line;
mod preview;
mod segment;
mod text;

use super::action::DesktopMode;
use sealedlines_app::{
    demo::{Script, Stage},
    phrase::{PHRASE_MAX_BYTES, PHRASE_MIN_CHARS},
};
use sealedlines_protocol::{
    LABEL_LIMIT,
    codes::MAX_PIXELS,
    transcript::{INPUT_LIMIT, RECORD_LIMIT},
};
use serde::Serialize;

pub use case::{
    CaseView, Comparison, OperationKind, OperationView, PreviousOption, PreviousStatus,
    RequestState, RequestView,
};
pub use codes::CodeMatrix;
pub use import::{DateOrder, Profile, RangeBounds, ReviewRow};
pub use line::{Exposure, Line};
pub(crate) use line::{private_lines, shown_lines, visible_lines};
pub use preview::{PreviewView, Purpose};
pub use segment::Segment;
pub use text::{ImportWarning, Notice, Refusal};

/// Un expediente en la lista del almacén.
#[derive(Clone, Serialize)]
pub struct CaseSummary {
    /// Identificador del recibo.
    pub id: String,
    /// Etiqueta que puso la persona; nulo si el expediente no tiene. Nunca
    /// lleva un nombre generado: ese lo compone la interfaz con `short_id`.
    pub label: Option<String>,
    /// Principio del recibo, para nombrar un expediente sin etiqueta.
    pub short_id: String,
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
    /// Tamaño máximo del archivo de una conversación, en bytes.
    pub import_max_bytes: usize,
    /// Número máximo de registros de una conversación.
    pub import_max_records: usize,
    /// Número máximo de píxeles de una imagen para el lector de códigos.
    pub scan_max_pixels: usize,
}
impl Limits {
    /// Los límites vigentes, tomados de las constantes que aplica el núcleo.
    pub const CORE: Self = Self {
        phrase_min_chars: PHRASE_MIN_CHARS,
        phrase_max_bytes: PHRASE_MAX_BYTES,
        label_max_chars: LABEL_LIMIT,
        import_max_bytes: INPUT_LIMIT,
        import_max_records: RECORD_LIMIT,
        scan_max_pixels: MAX_PIXELS,
    };
}

/// Por qué no se pudo leer el archivo elegido como conversación.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ImportReason {
    /// El archivo no se pudo abrir o no es de una clase admitida.
    Input,
    /// No es texto UTF-8 legible.
    Encoding,
    /// No tiene el formato de una conversación exportada.
    Header,
    /// No es la exportación de un chat de Telegram.
    Json,
    /// Supera el tamaño máximo.
    Size,
    /// Tiene demasiados registros.
    Count,
}

/// Ayuda que la interfaz debe enseñar junto al fallo de una acción.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "topic", rename_all = "lowercase")]
pub enum Help {
    /// Qué archivo se esperaba y cómo exportarlo.
    Import {
        /// Motivo por el que no se leyó.
        reason: ImportReason,
    },
}

/// Etapa del ejemplo ficticio, por su nombre.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum DemoPhase {
    /// Entrega inicial hecha: el lector puede pedir contexto.
    Delivered,
    /// Petición hecha: la fuente ficticia decide si amplía.
    Requested,
    /// Ampliación incorporada: el lector comprueba.
    Granted,
}
impl From<Stage> for DemoPhase {
    fn from(stage: Stage) -> Self {
        match stage {
            Stage::Delivered => Self::Delivered,
            Stage::Requested => Self::Requested,
            Stage::Granted => Self::Granted,
        }
    }
}

/// Guion del ejemplo ficticio: las posiciones que nombran sus textos.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct DemoScript {
    /// Posición de la entrega inicial.
    pub delivered: u16,
    /// Posición que el lector pide.
    pub requested: u16,
    /// Posiciones que siguen privadas cuando el ejemplo termina.
    pub withheld: Vec<u16>,
}
impl From<Script> for DemoScript {
    fn from(script: Script) -> Self {
        Self {
            delivered: script.delivered,
            requested: script.requested,
            withheld: script.withheld,
        }
    }
}

/// Pantalla que la interfaz debe mostrar, con sus datos.
#[derive(Clone, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Screen {
    /// Pantalla de inicio: elegir modo o abrir el ejemplo.
    Home {},
    /// Abrir o crear el almacén del modo elegido.
    Unlock {
        /// Ya hay un almacén creado para el modo.
        exists: bool,
    },
    /// Lista de expedientes del almacén abierto.
    Cases {
        /// Página, desde 0.
        page: usize,
        /// Expedientes de la página.
        cases: Vec<CaseSummary>,
        /// Hay otra página detrás de esta.
        has_next: bool,
        /// El almacén abierto admite importar una conversación: solo el de
        /// la fuente.
        can_import: bool,
    },
    /// Conversación importada, por páginas.
    Import {
        /// Página, desde 0.
        page: usize,
        /// Búsqueda que produjo esta lista; vacía si no se filtra. Pasar de
        /// página es pedir otra página de esta misma búsqueda.
        query: String,
        /// Registros de la conversación.
        total: usize,
        /// Fuente detectada.
        profile: Profile,
        /// Orden de las fechas, si ya se conoce.
        date_order: Option<DateOrder>,
        /// El orden lo indicó la persona y no el archivo.
        date_by_person: bool,
        /// Dos primeros campos de una fecha del archivo si hay que preguntar.
        date_question: Option<(u16, u16)>,
        /// Registros de la página.
        rows: Vec<ReviewRow>,
        /// Hay otra página de registros detrás de esta.
        has_next: bool,
        /// Registros entre los que cabe un tramo; nulo si ninguno puede
        /// entrar en uno.
        bounds: Option<RangeBounds>,
    },
    /// Tramo en revisión, ya con alias.
    Range {
        /// Mensajes del tramo.
        lines: Vec<Line>,
        /// Avisos que la persona debe aceptar.
        warnings: Vec<ImportWarning>,
    },
    /// Borrador aceptado, listo para elegir qué entregar.
    Draft {
        /// Mensajes del borrador.
        lines: Vec<Line>,
    },
    /// Expediente abierto.
    Case {
        /// El expediente.
        case: CaseView,
    },
    /// Vista de consentimiento antes de una decisión.
    Preview {
        /// Lo que se revisa.
        preview: PreviewView,
    },
    /// Una salida ya reservada, como códigos para la cámara del otro equipo.
    Codes {
        /// Qué es la salida.
        kind: OperationKind,
        /// Tamaño de la salida, en bytes.
        bytes: usize,
        /// Un código por trama, en orden.
        frames: Vec<CodeMatrix>,
    },
    /// Lector con cámara abierto: tramas distintas leídas y total anunciado.
    Scan {
        /// Tramas distintas ya leídas.
        received: usize,
        /// Tramas del envío; cero antes de la primera.
        total: usize,
    },
    /// Ejemplo ficticio en memoria.
    Demo {
        /// Lo que tiene delante quien actúa en esa etapa.
        lines: Vec<Line>,
        /// Recibo del ejemplo.
        receipt_id: String,
        /// Documentos que conoce el destinatario ficticio, si se han pedido.
        files: Option<Vec<String>>,
        /// Cuánto queda compartido y cuánto privado.
        exposure: Exposure,
        /// Posiciones ya entregadas que la fuente ficticia ve al decidir.
        authorized: Vec<u16>,
        /// Posición que el lector ficticio ha pedido, desde que la pide.
        proposed: Vec<u16>,
        /// Etapa del ejemplo.
        phase: DemoPhase,
        /// Posiciones que nombran los textos del ejemplo.
        script: DemoScript,
    },
}
/// Proyección completa que recibe la interfaz tras cada acción.
#[derive(Clone, Serialize)]
pub struct View {
    /// Modo elegido.
    pub mode: Option<DesktopMode>,
    /// No hay ningún almacén abierto.
    pub locked: bool,
    /// Pantalla que toca enseñar.
    pub screen: Screen,
    /// Aviso de estado para la persona, si hay alguno vigente.
    pub notice: Option<Notice>,
    /// Motivo del fallo de la última acción, para la persona.
    pub error: Option<Refusal>,
    /// Código estable del fallo, para el diagnóstico.
    pub error_code: Option<&'static str>,
    /// Ayuda que acompaña al fallo, si el núcleo decide que la merece.
    pub help: Option<Help>,
    /// Límites que aplican los formularios.
    pub limits: Limits,
}
