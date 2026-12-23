//! Acciones que la interfaz puede pedir. `Action` es el contrato de entrada IPC.
use sealedlines_app::Mode;
use serde::{Deserialize, Serialize};

/// Modo de la aplicación elegido por la persona.
#[derive(Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum DesktopMode {
    /// Quien emite.
    Source,
    /// Quien comprueba.
    Viewer,
}
impl DesktopMode {
    /// El modo tal como lo conoce la aplicación.
    pub(super) fn core(self) -> Mode {
        match self {
            Self::Source => Mode::Source,
            Self::Viewer => Mode::Viewer,
        }
    }
}

/// Alcance del borrado de pánico: el almacén del modo elegido o los dos.
#[derive(Clone, Copy, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum WipeScope {
    /// Solo el almacén del modo elegido.
    Current,
    /// Los almacenes de los dos modos.
    All,
}
impl WipeScope {
    /// El alcance tal como lo conoce la aplicación.
    pub(super) fn core(self) -> sealedlines_app::session::WipeScope {
        match self {
            Self::Current => sealedlines_app::session::WipeScope::Current,
            Self::All => sealedlines_app::session::WipeScope::All,
        }
    }
}

/// Lo que la interfaz puede pedir al núcleo. Es una lista cerrada.
#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Action {
    Status {},
    Interact {},
    Home {},
    Lock {},
    SelectMode {
        mode: DesktopMode,
    },
    Unlock {
        phrase: String,
        confirmation: Option<String>,
    },
    List {
        page: usize,
    },
    OpenCase {
        id: String,
    },
    Import {},
    ReviewPage {
        page: usize,
        query: String,
    },
    MarkBarrier {
        record: usize,
    },
    SetDateOrder {
        day_first: bool,
    },
    PrepareRange {
        start: usize,
        end: usize,
    },
    AcceptRange {
        boundaries: bool,
        participants: bool,
        warnings: bool,
    },
    PreviewInitial {
        label: String,
        slots: Vec<u16>,
    },
    Commit {
        preview_id: String,
        confirm_all: bool,
        /// Mostrar la salida como códigos en lugar de guardar un archivo.
        #[serde(default)]
        codes: bool,
    },
    ChooseExchange {},
    CodesDone {},
    ScanStart {},
    ScanFrame {
        width: usize,
        height: usize,
        /// Luminancia por filas, un byte por píxel, en base64.
        luma: String,
    },
    ScanCancel {},
    AcceptDelivery {
        preview_id: String,
    },
    Decide {
        preview_id: String,
        approve: bool,
        confirm_all: bool,
        #[serde(default)]
        codes: bool,
    },
    Request {
        position: u16,
        #[serde(default)]
        codes: bool,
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
    Retry {
        operation: String,
    },
    Delete {
        confirmed: bool,
    },
    ShareAgain {},
    Discard {},
    Demo {},
    DemoStep {
        approve: bool,
    },
    DemoCheck {
        different_receipt: bool,
    },
    DemoRecipient {},
    Panic {
        scope: WipeScope,
        confirmed: bool,
    },
    SetDuress {
        current: String,
        phrase: String,
        confirmation: String,
    },
    ClearDuress {},
}
impl Action {
    /// Nombre estable de la acción: el mismo que su etiqueta serde. Es lo único
    /// de una acción que puede salir en el diagnóstico; `Action` no deriva
    /// `Debug` porque transporta frases, búsquedas, etiquetas e identificadores.
    pub fn name(&self) -> &'static str {
        match self {
            Self::Status {} => "status",
            Self::Interact {} => "interact",
            Self::Home {} => "home",
            Self::Lock {} => "lock",
            Self::SelectMode { .. } => "select_mode",
            Self::Unlock { .. } => "unlock",
            Self::List { .. } => "list",
            Self::OpenCase { .. } => "open_case",
            Self::Import {} => "import",
            Self::ReviewPage { .. } => "review_page",
            Self::MarkBarrier { .. } => "mark_barrier",
            Self::SetDateOrder { .. } => "set_date_order",
            Self::PrepareRange { .. } => "prepare_range",
            Self::AcceptRange { .. } => "accept_range",
            Self::PreviewInitial { .. } => "preview_initial",
            Self::Commit { .. } => "commit",
            Self::ChooseExchange {} => "choose_exchange",
            Self::CodesDone {} => "codes_done",
            Self::ScanStart {} => "scan_start",
            Self::ScanFrame { .. } => "scan_frame",
            Self::ScanCancel {} => "scan_cancel",
            Self::AcceptDelivery { .. } => "accept_delivery",
            Self::Decide { .. } => "decide",
            Self::Request { .. } => "request",
            Self::Compare { .. } => "compare",
            Self::CancelRequest { .. } => "cancel_request",
            Self::ReactivateRequest { .. } => "reactivate_request",
            Self::Retry { .. } => "retry",
            Self::Delete { .. } => "delete",
            Self::ShareAgain {} => "share_again",
            Self::Discard {} => "discard",
            Self::Demo {} => "demo",
            Self::DemoStep { .. } => "demo_step",
            Self::DemoCheck { .. } => "demo_check",
            Self::DemoRecipient {} => "demo_recipient",
            Self::Panic { .. } => "panic",
            Self::SetDuress { .. } => "set_duress",
            Self::ClearDuress {} => "clear_duress",
        }
    }
    /// Acciones que no dejan ninguna constancia, ni siquiera su nombre: un
    /// registro que dijera que se configuró una frase de coacción la delataría.
    pub(super) fn is_unlogged(&self) -> bool {
        matches!(self, Self::SetDuress { .. } | Self::ClearDuress {})
    }
    /// Sondeo periódico, señal de actividad o imagen de la cámara: no describe
    /// una decisión del usuario y llega varias veces por segundo.
    pub(super) fn is_polling(&self) -> bool {
        matches!(
            self,
            Self::Status {} | Self::Interact {} | Self::ScanFrame { .. }
        )
    }
}
/// Palabra fija del modo para el diagnóstico.
pub(super) fn mode_token(mode: Option<DesktopMode>) -> &'static str {
    match mode {
        Some(DesktopMode::Source) => "source",
        Some(DesktopMode::Viewer) => "viewer",
        None => "none",
    }
}
