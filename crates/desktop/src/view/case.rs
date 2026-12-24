//! Proyección de un expediente abierto. Todo lo que la interfaz puede
//! ofrecer llega decidido: cada permiso se calcula con la misma comprobación
//! que ejecuta la acción correspondiente.
use super::line::{Line, shown_lines, visible_lines};
use sealedlines_app::{Mode, cases::OfferedOutput};
use sealedlines_protocol::{
    Comparison as CoreComparison, Operation, Previous, PreviousStatus as CorePreviousStatus,
    RequestState as CoreRequestState, SourceCase, ViewerCase,
};
use serde::Serialize;

/// Cotejo del identificador del recibo que hace el lector.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Comparison {
    /// Aún no se ha cotejado.
    #[serde(rename = "pendiente")]
    Pending,
    /// Coincide con el de la fuente.
    #[serde(rename = "cotejado")]
    Matched,
    /// No coincide: el expediente queda en pausa.
    #[serde(rename = "discrepancia")]
    Mismatch,
}
impl From<CoreComparison> for Comparison {
    fn from(comparison: CoreComparison) -> Self {
        match comparison {
            CoreComparison::Pending => Self::Pending,
            CoreComparison::Matched => Self::Matched,
            CoreComparison::Mismatch => Self::Mismatch,
        }
    }
}

/// Estado de una petición de contexto hecha con el expediente.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum RequestState {
    /// La posición pedida ya está a la vista.
    #[serde(rename = "satisfecha")]
    Satisfied,
    /// Activa.
    #[serde(rename = "pendiente")]
    Pending,
    /// Cancelada por la persona.
    #[serde(rename = "cancelada")]
    Cancelled,
}
impl From<CoreRequestState> for RequestState {
    fn from(state: CoreRequestState) -> Self {
        match state {
            CoreRequestState::Satisfied => Self::Satisfied,
            CoreRequestState::Pending => Self::Pending,
            CoreRequestState::Cancelled => Self::Cancelled,
        }
    }
}

/// Qué es una salida reservada o un documento de intercambio.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum OperationKind {
    /// Entrega inicial.
    Initial,
    /// Petición de contexto.
    Request,
    /// Ampliación.
    Grant,
}
impl From<Operation> for OperationKind {
    fn from(operation: Operation) -> Self {
        match operation {
            Operation::Initial => Self::Initial,
            Operation::Request => Self::Request,
            Operation::Grant => Self::Grant,
        }
    }
}

/// Por qué se puede, o no, pedir la posición anterior a una visible.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum PreviousStatus {
    /// Existe en el tramo y sigue privada.
    Eligible,
    /// La línea visible es la primera del tramo: no hay anterior.
    Start,
    /// La anterior ya está a la vista.
    Visible,
}

/// «Pedir el anterior» de una línea visible del lector.
#[derive(Clone, Serialize)]
pub struct PreviousOption {
    /// Posición de la línea visible.
    pub position: u16,
    /// Si se puede pedir la anterior y por qué.
    pub status: PreviousStatus,
    /// Posición que se pediría, solo si el núcleo aceptaría ahora la petición.
    pub request: Option<u16>,
}
impl From<Previous> for PreviousOption {
    fn from(previous: Previous) -> Self {
        Self {
            position: previous.position,
            status: previous.status.into(),
            request: previous.request,
        }
    }
}
impl From<CorePreviousStatus> for PreviousStatus {
    fn from(status: CorePreviousStatus) -> Self {
        match status {
            CorePreviousStatus::Eligible => Self::Eligible,
            CorePreviousStatus::Start => Self::Start,
            CorePreviousStatus::Visible => Self::Visible,
        }
    }
}

/// Una petición hecha con el expediente y lo que el núcleo admite hacer con
/// ella ahora.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct RequestView {
    /// Posición pedida.
    pub position: u16,
    /// Estado de la petición.
    pub state: RequestState,
    /// Se puede cancelar ahora.
    pub cancellable: bool,
    /// Se puede reactivar ahora.
    pub reactivable: bool,
}

/// Una salida reservada del expediente.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct OperationView {
    /// Nombre de la salida: el que cita la acción que la repite.
    pub name: String,
    /// Qué es.
    pub kind: OperationKind,
    /// Consta como escrita.
    pub written: bool,
    /// Se puede exportar otra vez ahora. La fuente repite todo lo que firmó;
    /// el lector, solo las peticiones que siguen activas.
    pub retryable: bool,
}
impl OperationView {
    /// Una salida reservada en un almacén del modo dado.
    fn of(mode: Mode, output: &OfferedOutput) -> Self {
        let id = &output.reserved.operation_id;
        Self {
            name: id.as_str().to_owned(),
            kind: id.kind(mode).into(),
            written: output.reserved.written,
            retryable: output.retryable,
        }
    }
}
/// Las salidas reservadas en un almacén del modo dado.
fn operations(mode: Mode, outputs: &[OfferedOutput]) -> Vec<OperationView> {
    outputs
        .iter()
        .map(|output| OperationView::of(mode, output))
        .collect()
}

/// Un expediente abierto, de la fuente o del lector.
#[derive(Clone, Serialize)]
pub struct CaseView {
    /// Identificador del recibo.
    pub receipt_id: String,
    /// Etiqueta del destinatario; solo en la fuente.
    pub label: Option<String>,
    /// Posiciones del recibo.
    pub lines: Vec<Line>,
    /// Posiciones que la fuente ya ha autorizado.
    pub authorized: Vec<u16>,
    /// Cotejo del recibo; solo en el lector.
    pub comparison: Option<Comparison>,
    /// Peticiones hechas, cada una con lo que se puede hacer con ella.
    pub requests: Vec<RequestView>,
    /// Salidas reservadas, cada una con lo que es y lo que admite.
    pub operations: Vec<OperationView>,
    /// Posiciones recién añadidas por una ampliación.
    pub new_positions: Vec<u16>,
    /// El expediente admite abrir un intercambio, leer códigos y pedir más
    /// contexto: `false` mientras el cotejo del lector discrepe.
    pub can_exchange: bool,
    /// El expediente admite compartir de nuevo desde su tramo: solo el de la
    /// fuente, que es quien lo tiene.
    pub can_share_again: bool,
    /// Posiciones cuya petición el núcleo aceptaría ahora.
    pub requestable: Vec<u16>,
    /// «Pedir el anterior» de cada línea visible del lector, en orden.
    pub previous: Vec<PreviousOption>,
    /// El recibo tal como lo tiene a la vista quien recibe: lo no autorizado
    /// queda como hueco, y en la v2 también el relleno. Solo en la fuente;
    /// vacío en el lector.
    pub recipient: Vec<Line>,
}

impl CaseView {
    /// Expediente de la fuente: todo el tramo y lo ya autorizado.
    pub(crate) fn of_source(id: String, source: &SourceCase, outputs: &[OfferedOutput]) -> Self {
        Self {
            recipient: shown_lines(source.recipient_lines()),
            receipt_id: id,
            label: Some(source.recipient_label().into()),
            new_positions: Vec::new(),
            lines: shown_lines(source.own_lines()),
            authorized: source.authorized(),
            comparison: None,
            requests: Vec::new(),
            can_exchange: true,
            can_share_again: true,
            requestable: Vec::new(),
            previous: Vec::new(),
            operations: operations(Mode::Source, outputs),
        }
    }
    /// Expediente del lector: lo recibido, el cotejo y sus peticiones. Lo que
    /// se puede hacer llega decidido del dominio; aquí solo se copia.
    pub(crate) fn of_viewer(id: String, viewer: &ViewerCase, outputs: &[OfferedOutput]) -> Self {
        let permissions = viewer.permissions();
        Self {
            receipt_id: id,
            label: None,
            new_positions: Vec::new(),
            lines: visible_lines(viewer),
            authorized: Vec::new(),
            recipient: Vec::new(),
            comparison: Some(viewer.comparison().into()),
            can_exchange: viewer.can_exchange(),
            can_share_again: false,
            requestable: permissions.requestable,
            previous: permissions.previous.into_iter().map(Into::into).collect(),
            requests: viewer
                .request_states()
                .into_iter()
                .map(|(position, state)| RequestView {
                    position,
                    state: state.into(),
                    cancellable: permissions.cancellable.contains(&position),
                    reactivable: permissions.reactivable.contains(&position),
                })
                .collect(),
            operations: operations(Mode::Viewer, outputs),
        }
    }
}
