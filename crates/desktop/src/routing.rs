//! De la acción que llega por IPC a la familia que la atiende. `Action` es
//! el contrato plano de entrada. [`Action::family`] asigna cada variante a
//! una familia en un único `match` sin comodín: una acción nueva no compila
//! hasta que tiene familia. Cada familia convierte las suyas a un tipo
//! propio, con frases protegidas, decisiones, medios y confirmaciones en
//! lugar de booleanos sueltos, y su manejador no compila hasta atenderlas
//! todas.
use super::action::{Action, DesktopMode, WipeScope};
use sealedlines_app::{OperationId, demo::Forgery};
use sealedlines_protocol::{
    Decision,
    transcript::{Confirmations, DateOrder},
};
use zeroize::Zeroizing;

/// Medio que la persona eligió para una salida.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Medium {
    /// Archivo de intercambio, en la ruta que elija en el diálogo.
    File,
    /// Códigos en pantalla, sin archivo.
    Codes,
}
impl Medium {
    fn of(codes: bool) -> Self {
        if codes { Self::Codes } else { Self::File }
    }
}

/// Sesión: modo, almacén abierto, coacción y pánico.
pub(super) enum SessionAction {
    Status,
    Interact,
    Home,
    Lock,
    SelectMode(DesktopMode),
    Unlock {
        phrase: Zeroizing<String>,
        confirmation: Option<Zeroizing<String>>,
    },
    Panic {
        scope: WipeScope,
        confirmed: bool,
    },
    SetDuress {
        current: Zeroizing<String>,
        phrase: Zeroizing<String>,
        confirmation: Zeroizing<String>,
    },
    ClearDuress,
}

/// Expedientes del almacén abierto y sus salidas reservadas.
pub(super) enum CaseAction {
    List { page: usize },
    Open { id: String },
    Delete { confirmed: bool },
    Discard,
    ShareAgain,
    Retry(OperationId),
}

/// Importación de una conversación y revisión de un tramo.
pub(super) enum ImportAction {
    Import,
    ReviewPage { page: usize, query: String },
    MarkBarrier { record: usize },
    SetDateOrder(DateOrder),
    PrepareRange { start: usize, end: usize },
    AcceptRange(Confirmations),
}

/// Consentimiento, entregas y peticiones.
pub(super) enum ExchangeAction {
    PreviewInitial {
        label: String,
        slots: Vec<u16>,
    },
    Commit {
        preview_id: String,
        confirm_all: bool,
        medium: Medium,
    },
    Decide {
        preview_id: String,
        decision: Decision,
        medium: Medium,
    },
    Choose,
    AcceptDelivery {
        preview_id: String,
    },
    Request {
        position: u16,
        medium: Medium,
    },
    Compare {
        id: String,
    },
    CancelRequest {
        position: u16,
    },
    ReactivateRequest {
        position: u16,
    },
}

/// Códigos para la cámara: mostrar una salida y leer un envío.
pub(super) enum CodesAction {
    Done,
    ScanStart,
    ScanFrame {
        width: usize,
        height: usize,
        luma: String,
    },
    ScanCancel,
}

/// Ejemplo ficticio en memoria.
pub(super) enum DemoAction {
    Start,
    Step(Decision),
    Check(Forgery),
    Recipient,
}

/// Familia que atiende una acción.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Family {
    Session,
    Case,
    Import,
    Exchange,
    Codes,
    Demo,
}

impl Action {
    /// Familia de la acción. Sin comodín: el compilador exige asignar cada
    /// acción nueva.
    pub(super) fn family(&self) -> Family {
        match self {
            Self::Status {}
            | Self::Interact {}
            | Self::Home {}
            | Self::Lock {}
            | Self::SelectMode { .. }
            | Self::Unlock { .. }
            | Self::Panic { .. }
            | Self::SetDuress { .. }
            | Self::ClearDuress {} => Family::Session,
            Self::List { .. }
            | Self::OpenCase { .. }
            | Self::Delete { .. }
            | Self::Discard {}
            | Self::ShareAgain {}
            | Self::Retry { .. } => Family::Case,
            Self::Import {}
            | Self::ReviewPage { .. }
            | Self::MarkBarrier { .. }
            | Self::SetDateOrder { .. }
            | Self::PrepareRange { .. }
            | Self::AcceptRange { .. } => Family::Import,
            Self::PreviewInitial { .. }
            | Self::Commit { .. }
            | Self::Decide { .. }
            | Self::ChooseExchange {}
            | Self::AcceptDelivery { .. }
            | Self::Request { .. }
            | Self::Compare { .. }
            | Self::CancelRequest { .. }
            | Self::ReactivateRequest { .. } => Family::Exchange,
            Self::CodesDone {}
            | Self::ScanStart {}
            | Self::ScanFrame { .. }
            | Self::ScanCancel {} => Family::Codes,
            Self::Demo {}
            | Self::DemoStep { .. }
            | Self::DemoCheck { .. }
            | Self::DemoRecipient {} => Family::Demo,
        }
    }
}

/// Una acción ya asignada a su familia y convertida a su tipo.
pub(super) enum Routed {
    Session(SessionAction),
    Case(CaseAction),
    Import(ImportAction),
    Exchange(ExchangeAction),
    Codes(CodesAction),
    Demo(DemoAction),
}

/// La familia asignada a una acción no la convierte: defecto de este
/// módulo, que la prueba `every_action_reaches_its_family` detecta.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Unrouted;

impl TryFrom<Action> for Routed {
    type Error = Unrouted;
    fn try_from(action: Action) -> Result<Self, Unrouted> {
        match action.family() {
            Family::Session => SessionAction::try_from(action).map(Self::Session),
            Family::Case => CaseAction::try_from(action).map(Self::Case),
            Family::Import => ImportAction::try_from(action).map(Self::Import),
            Family::Exchange => ExchangeAction::try_from(action).map(Self::Exchange),
            Family::Codes => CodesAction::try_from(action).map(Self::Codes),
            Family::Demo => DemoAction::try_from(action).map(Self::Demo),
        }
    }
}

/// Decisión de la fuente tal como la envía la interfaz.
fn decision(approve: bool, confirm_all: bool) -> Decision {
    if approve {
        Decision::Approve { confirm_all }
    } else {
        Decision::Deny
    }
}

impl TryFrom<Action> for SessionAction {
    type Error = Unrouted;
    fn try_from(action: Action) -> Result<Self, Unrouted> {
        Ok(match action {
            Action::Status {} => Self::Status,
            Action::Interact {} => Self::Interact,
            Action::Home {} => Self::Home,
            Action::Lock {} => Self::Lock,
            Action::SelectMode { mode } => Self::SelectMode(mode),
            Action::Unlock {
                phrase,
                confirmation,
            } => Self::Unlock {
                phrase: Zeroizing::new(phrase),
                confirmation: confirmation.map(Zeroizing::new),
            },
            Action::Panic { scope, confirmed } => Self::Panic { scope, confirmed },
            Action::SetDuress {
                current,
                phrase,
                confirmation,
            } => Self::SetDuress {
                current: Zeroizing::new(current),
                phrase: Zeroizing::new(phrase),
                confirmation: Zeroizing::new(confirmation),
            },
            Action::ClearDuress {} => Self::ClearDuress,
            _ => return Err(Unrouted),
        })
    }
}

impl TryFrom<Action> for CaseAction {
    type Error = Unrouted;
    fn try_from(action: Action) -> Result<Self, Unrouted> {
        Ok(match action {
            Action::List { page } => Self::List { page },
            Action::OpenCase { id } => Self::Open { id },
            Action::Delete { confirmed } => Self::Delete { confirmed },
            Action::Discard {} => Self::Discard,
            Action::ShareAgain {} => Self::ShareAgain,
            Action::Retry { operation } => Self::Retry(OperationId::from_stored(operation)),
            _ => return Err(Unrouted),
        })
    }
}

impl TryFrom<Action> for ImportAction {
    type Error = Unrouted;
    fn try_from(action: Action) -> Result<Self, Unrouted> {
        Ok(match action {
            Action::Import {} => Self::Import,
            Action::ReviewPage { page, query } => Self::ReviewPage { page, query },
            Action::MarkBarrier { record } => Self::MarkBarrier { record },
            Action::SetDateOrder { day_first: true } => Self::SetDateOrder(DateOrder::DayMonth),
            Action::SetDateOrder { day_first: false } => Self::SetDateOrder(DateOrder::MonthDay),
            Action::PrepareRange { start, end } => Self::PrepareRange { start, end },
            Action::AcceptRange {
                boundaries,
                participants,
                warnings,
            } => Self::AcceptRange(Confirmations {
                boundaries,
                participants,
                warnings,
            }),
            _ => return Err(Unrouted),
        })
    }
}

impl TryFrom<Action> for ExchangeAction {
    type Error = Unrouted;
    fn try_from(action: Action) -> Result<Self, Unrouted> {
        Ok(match action {
            Action::PreviewInitial { label, slots } => Self::PreviewInitial { label, slots },
            Action::Commit {
                preview_id,
                confirm_all,
                codes,
            } => Self::Commit {
                preview_id,
                confirm_all,
                medium: Medium::of(codes),
            },
            Action::Decide {
                preview_id,
                approve,
                confirm_all,
                codes,
            } => Self::Decide {
                preview_id,
                decision: decision(approve, confirm_all),
                medium: Medium::of(codes),
            },
            Action::ChooseExchange {} => Self::Choose,
            Action::AcceptDelivery { preview_id } => Self::AcceptDelivery { preview_id },
            Action::Request { position, codes } => Self::Request {
                position,
                medium: Medium::of(codes),
            },
            Action::Compare { id } => Self::Compare { id },
            Action::CancelRequest { position } => Self::CancelRequest { position },
            Action::ReactivateRequest { position } => Self::ReactivateRequest { position },
            _ => return Err(Unrouted),
        })
    }
}

impl TryFrom<Action> for CodesAction {
    type Error = Unrouted;
    fn try_from(action: Action) -> Result<Self, Unrouted> {
        Ok(match action {
            Action::CodesDone {} => Self::Done,
            Action::ScanStart {} => Self::ScanStart,
            Action::ScanFrame {
                width,
                height,
                luma,
            } => Self::ScanFrame {
                width,
                height,
                luma,
            },
            Action::ScanCancel {} => Self::ScanCancel,
            _ => return Err(Unrouted),
        })
    }
}

impl TryFrom<Action> for DemoAction {
    type Error = Unrouted;
    fn try_from(action: Action) -> Result<Self, Unrouted> {
        Ok(match action {
            Action::Demo {} => Self::Start,
            // El ejemplo nunca deja todo el tramo a la vista.
            Action::DemoStep { approve } => Self::Step(decision(approve, false)),
            Action::DemoCheck {
                different_receipt: true,
            } => Self::Check(Forgery::OtherReceipt),
            Action::DemoCheck {
                different_receipt: false,
            } => Self::Check(Forgery::Tampered),
            Action::DemoRecipient {} => Self::Recipient,
            _ => return Err(Unrouted),
        })
    }
}
