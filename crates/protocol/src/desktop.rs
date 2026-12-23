//! Controlador local sin ventana. React solo recibe proyecciones por lista positiva.
use crate::{
    Comparison, Document, FrozenLine, SourceCase, SourcePreview, ViewerCase, VisibleLine,
    app::{self, AppError, ExportResult, Output},
    codes::{self, Assembler, CodeError, Matrix, Progress},
    duress::{self, DuressError},
    read_compact, read_document,
    transcript::{ImportError, ImportSession, RangeReview, Warning},
    vault::{Mode, Vault, VaultError},
    verify_initial,
};
use serde::{Deserialize, Serialize};
use std::{
    path::PathBuf,
    time::{Duration, SystemTime},
};
use zeroize::Zeroizing;

#[derive(Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum DesktopMode {
    Source,
    Viewer,
}
impl DesktopMode {
    fn core(self) -> Mode {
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
    Current,
    All,
}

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
    fn is_unlogged(&self) -> bool {
        matches!(self, Self::SetDuress { .. } | Self::ClearDuress {})
    }
    /// Sondeo periódico, señal de actividad o imagen de la cámara: no describe
    /// una decisión del usuario y llega varias veces por segundo.
    fn is_polling(&self) -> bool {
        matches!(
            self,
            Self::Status {} | Self::Interact {} | Self::ScanFrame { .. }
        )
    }
}
/// Fallo de una acción: `message` es el texto que ve el usuario y `code` el
/// código estable que sale en el diagnóstico. El mensaje nunca se registra.
struct Failure {
    message: String,
    code: &'static str,
}
impl From<crate::Error> for Failure {
    fn from(error: crate::Error) -> Self {
        Self {
            message: error.to_string(),
            code: error.code(),
        }
    }
}
impl From<VaultError> for Failure {
    fn from(error: VaultError) -> Self {
        Self {
            message: error.to_string(),
            code: error.code(),
        }
    }
}
impl From<ImportError> for Failure {
    fn from(error: ImportError) -> Self {
        Self {
            message: error.to_string(),
            code: error.code(),
        }
    }
}
impl From<DuressError> for Failure {
    fn from(error: DuressError) -> Self {
        Self {
            message: error.to_string(),
            code: "UI_INPUT",
        }
    }
}
impl From<CodeError> for Failure {
    fn from(error: CodeError) -> Self {
        Self {
            message: error.to_string(),
            code: error.code(),
        }
    }
}
impl From<AppError> for Failure {
    fn from(error: AppError) -> Self {
        Self {
            message: error.to_string(),
            code: error.code(),
        }
    }
}
/// Fallo detectado en el propio controlador, con un código explícito.
fn fail(code: &'static str, message: &'static str) -> Failure {
    Failure {
        message: message.into(),
        code,
    }
}
/// Fallo de una biblioteca ajena en el ejemplo ficticio. La interfaz conserva
/// su texto; el diagnóstico solo recibe el código.
fn demo_internal(error: impl std::fmt::Display) -> Failure {
    Failure {
        message: error.to_string(),
        code: "DEMO_INTERNAL",
    }
}
/// Medio de una salida: códigos en pantalla o la ruta elegida en el diálogo.
/// Sin códigos y sin ruta, la persona canceló.
fn output(codes: bool, path: &Option<PathBuf>) -> Option<Output<'_>> {
    if codes {
        Some(Output::Codes)
    } else {
        path.as_deref().map(Output::File)
    }
}
fn mode_token(mode: Option<DesktopMode>) -> &'static str {
    match mode {
        Some(DesktopMode::Source) => "source",
        Some(DesktopMode::Viewer) => "viewer",
        None => "none",
    }
}
pub trait Dialogs {
    fn open(&self, transcript: bool) -> Option<PathBuf>;
    fn save(&self, name: &str) -> Option<PathBuf>;
}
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
fn private_lines(rows: &[FrozenLine]) -> Vec<Line> {
    rows.iter()
        .enumerate()
        .map(|(i, r)| Line::Revealed {
            position: i as u16 + 1,
            alias: r.alias.clone(),
            text: r.text.clone(),
        })
        .collect()
}
#[derive(Clone, Serialize)]
pub struct CaseSummary {
    pub id: String,
    pub label: String,
}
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
#[derive(Clone, Serialize)]
pub struct Exposure {
    pub total: usize,
    pub shared: usize,
    pub private: usize,
    pub private_percent: String,
}
impl Exposure {
    fn from_lines(lines: &[Line]) -> Self {
        let total = lines.len();
        let private = lines
            .iter()
            .filter(|l| matches!(l, Line::Private { .. }))
            .count();
        let hundredths = (private * 10_000 + total / 2)
            .checked_div(total)
            .unwrap_or(0);
        Self {
            total,
            shared: total - private,
            private,
            private_percent: format!("{},{:02}", hundredths / 100, hundredths % 100),
        }
    }
}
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
enum Pending {
    Initial {
        source: Box<SourceCase>,
        preview: SourcePreview,
    },
    Grant {
        id: String,
        preview: SourcePreview,
    },
    Delivery {
        id: String,
        bytes: Vec<u8>,
        initial: bool,
    },
    Retry {
        id: String,
        operation: String,
    },
}
struct Ticket {
    id: String,
    created: SystemTime,
    pending: Pending,
}
/// Lectura con cámara en curso. Solo existe mientras la pantalla del lector
/// está abierta; no guarda imágenes.
struct Scan {
    assembler: Assembler,
    /// Motivos de rechazo ya anotados: ninguno se repite en cada imagen.
    rejected: Vec<CodeError>,
}
struct Demo {
    files: Vec<String>,
    source: SourceCase,
    viewer: ViewerCase,
    request: Option<Vec<u8>>,
    stage: u8,
}

pub struct Controller {
    root: PathBuf,
    mode: Option<DesktopMode>,
    vault: Option<Vault>,
    import: Option<ImportSession>,
    range: Option<RangeReview>,
    draft: Option<Vec<FrozenLine>>,
    ticket: Option<Ticket>,
    current: Option<String>,
    demo: Option<Demo>,
    scan: Option<Scan>,
    screen: Screen,
    message: String,
    last_activity: SystemTime,
}
impl Controller {
    pub fn new(root: PathBuf) -> Self {
        Self {
            root,
            mode: None,
            vault: None,
            import: None,
            range: None,
            draft: None,
            ticket: None,
            current: None,
            demo: None,
            scan: None,
            screen: Screen::Home {},
            message: String::new(),
            last_activity: SystemTime::now(),
        }
    }
    pub fn view(&mut self) -> View {
        self.check_time();
        self.projection(None)
    }
    fn projection(&self, failure: Option<Failure>) -> View {
        let (error, error_code) = match failure {
            Some(failure) => (Some(failure.message), Some(failure.code)),
            None => (None, None),
        };
        View {
            mode: self.mode,
            locked: self.vault.is_none(),
            screen: self.screen.clone(),
            message: self.message.clone(),
            error,
            error_code,
        }
    }
    pub fn lock(&mut self) {
        // Se llama de forma redundante desde varios hilos y caminos: solo se
        // registra cuando de verdad se cierra un almacén abierto.
        if self.vault.is_some() {
            // El cierre del almacén lo anota `vault.close`; esto añade el contexto.
            tracing::debug!(
                event_name = "vault.lock",
                mode = mode_token(self.mode),
                "Almacén bloqueado y borradores descartados"
            );
        }
        self.vault = None;
        self.import = None;
        self.range = None;
        self.draft = None;
        self.ticket = None;
        self.current = None;
        self.demo = None;
        self.scan = None;
        self.screen = if self.mode.is_some() {
            Screen::Unlock {
                exists: self.path().is_ok_and(|p| p.exists()),
            }
        } else {
            Screen::Home {}
        };
        self.message = "Almacén bloqueado. Los borradores se han descartado".into();
    }
    fn check_time(&mut self) {
        if self.vault.is_none() {
            return;
        }
        match SystemTime::now().duration_since(self.last_activity) {
            Ok(idle) if idle < Duration::from_secs(300) => return,
            Ok(_) => tracing::info!(
                event_name = "session.auto_lock",
                reason = "idle",
                "Bloqueo automático por inactividad"
            ),
            // El reloj del sistema retrocedió: no se puede medir la inactividad.
            Err(_) => tracing::warn!(
                event_name = "session.auto_lock",
                reason = "clock",
                "Bloqueo automático: el reloj del sistema retrocedió"
            ),
        }
        self.lock();
    }
    fn path(&self) -> Result<PathBuf, Failure> {
        Ok(self.root.join(duress::store_name(
            self.mode
                .ok_or_else(|| fail("UI_MODE", "Elige un modo"))?
                .core(),
        )))
    }
    fn vault(&mut self) -> Result<&mut Vault, Failure> {
        self.check_time();
        if self.vault.is_none() {
            tracing::debug!(
                event_name = "session.guard_denied",
                reason = "locked",
                "Acción denegada: el almacén está bloqueado"
            );
        }
        self.vault
            .as_mut()
            .ok_or_else(|| fail("UI_LOCKED", "Desbloquea el almacén"))
    }
    fn role(&mut self, mode: DesktopMode) -> Result<(), Failure> {
        self.vault()?;
        if self.mode != Some(mode) {
            tracing::debug!(
                event_name = "session.guard_denied",
                reason = "wrong_mode",
                "Acción denegada: pertenece al otro modo"
            );
            return Err(fail("UI_MODE", "Esta operación pertenece al otro modo"));
        }
        Ok(())
    }
    fn id(&self) -> Result<String, Failure> {
        self.current
            .clone()
            .ok_or_else(|| fail("UI_STATE", "Abre un expediente"))
    }
    pub fn dispatch(&mut self, action: Action, dialogs: &dyn Dialogs) -> View {
        // Una operación por acción, con un identificador aleatorio propio. El
        // sondeo va a nivel TRACE para no escribir una línea por segundo.
        let span = if action.is_unlogged() {
            tracing::Span::none()
        } else if action.is_polling() {
            tracing::trace_span!(
                "operation",
                operation = action.name(),
                correlation_id = %uuid::Uuid::new_v4().simple(),
                outcome = tracing::field::Empty,
                error_code = tracing::field::Empty,
            )
        } else {
            tracing::info_span!(
                "operation",
                operation = action.name(),
                correlation_id = %uuid::Uuid::new_v4().simple(),
                outcome = tracing::field::Empty,
                error_code = tracing::field::Empty,
            )
        };
        let _operation = span.enter();
        self.check_time();
        // Ni el sondeo ni las imágenes de la cámara cuentan como actividad de
        // la persona: no aplazan el bloqueo por inactividad.
        if !matches!(action, Action::Status {} | Action::ScanFrame { .. }) {
            self.last_activity = SystemTime::now();
        }
        match self.handle(action, dialogs) {
            Ok(()) => self.projection(None),
            Err(failure) => {
                span.record("outcome", "error");
                span.record("error_code", failure.code);
                self.projection(Some(failure))
            }
        }
    }
    fn ticket(&mut self, id: &str) -> Result<Pending, Failure> {
        let reason = match self.ticket.take() {
            None => "missing",
            Some(ticket) if ticket.id != id => "mismatch",
            Some(ticket)
                if SystemTime::now()
                    .duration_since(ticket.created)
                    .map_or(true, |d| d >= Duration::from_secs(120)) =>
            {
                "expired"
            }
            Some(ticket) => return Ok(ticket.pending),
        };
        tracing::warn!(
            event_name = "consent.ticket_rejected",
            reason,
            "Vista de consentimiento rechazada; hay que revisarla de nuevo"
        );
        Err(fail("UI_TICKET", "Vuelve a revisar la selección"))
    }
    fn show_ticket(&mut self, pending: Pending, mut view: PreviewView) {
        tracing::debug!(
            event_name = "consent.ticket_issued",
            purpose = match &pending {
                Pending::Initial { .. } => "initial",
                Pending::Grant { .. } => "grant",
                Pending::Delivery { .. } => "delivery",
                Pending::Retry { .. } => "retry",
            },
            "Vista de consentimiento emitida"
        );
        let id = uuid::Uuid::new_v4().to_string();
        view.id = id.clone();
        self.ticket = Some(Ticket {
            id,
            created: SystemTime::now(),
            pending,
        });
        self.screen = Screen::Preview { preview: view };
    }
    fn source_preview(source: &SourceCase, preview: &SourcePreview, purpose: &str) -> PreviewView {
        let cumulative: Vec<Line> = source
            .private_lines()
            .iter()
            .enumerate()
            .map(|(i, r)| {
                let position = i as u16 + 1;
                if preview.cumulative().contains(&position) {
                    Line::Revealed {
                        position,
                        alias: r.alias.clone(),
                        text: r.text.clone(),
                    }
                } else {
                    Line::Private { position }
                }
            })
            .collect();
        PreviewView {
            exposure: Some(Exposure::from_lines(&cumulative)),
            id: String::new(),
            purpose: purpose.into(),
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
    fn list(&mut self, page: usize) -> Result<(), Failure> {
        self.ticket = None;
        self.current = None;
        let mode = self.mode;
        let vault = self.vault()?;
        let mut cases = Vec::new();
        for id in vault.list_cases(page)? {
            let label = if mode == Some(DesktopMode::Source) {
                vault.load_source(&id)?.recipient_label().to_owned()
            } else {
                format!("Recibo {}…", &id[..8])
            };
            cases.push(CaseSummary { id, label });
        }
        self.screen = Screen::Cases { page, cases };
        Ok(())
    }
    fn open_case(&mut self, id: String) -> Result<(), Failure> {
        let mode = self.mode;
        let vault = self.vault()?;
        let operations = vault.operations(&id)?;
        let case = if mode == Some(DesktopMode::Source) {
            let source = vault.load_source(&id)?;
            CaseView {
                receipt_id: id.clone(),
                label: Some(source.recipient_label().into()),
                new_positions: Vec::new(),
                lines: private_lines(source.private_lines()),
                authorized: source.authorized(),
                comparison: None,
                requests: Vec::new(),
                operations,
            }
        } else {
            let viewer = vault.load_viewer(&id)?;
            CaseView {
                receipt_id: id.clone(),
                label: None,
                new_positions: Vec::new(),
                lines: viewer.visible_lines().into_iter().map(Line::from).collect(),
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
        };
        self.current = Some(id);
        self.ticket = None;
        self.screen = Screen::Case { case };
        Ok(())
    }
    fn review_page(&mut self, page: usize, query: &str) -> Result<(), Failure> {
        self.role(DesktopMode::Source)?;
        let import = self
            .import
            .as_ref()
            .ok_or_else(|| fail("UI_STATE", "Importa una conversación"))?;
        let skip = page
            .checked_mul(100)
            .ok_or_else(|| fail("UI_INPUT", "Página fuera de límites"))?;
        let query = query.to_lowercase();
        let rows = import
            .records()
            .iter()
            .enumerate()
            .filter(|(_, r)| {
                query.is_empty()
                    || r.text.to_lowercase().contains(&query)
                    || r.label
                        .as_ref()
                        .is_some_and(|l| l.to_lowercase().contains(&query))
            })
            .skip(skip)
            .take(100)
            .map(|(i, r)| ReviewRow {
                record: i + 1,
                first_line: r.first_line,
                last_line: r.last_line,
                header: r.header.clone(),
                label: r.label.clone(),
                text: r.text.chars().take(8192).collect(),
                truncated: r.text.chars().nth(8192).is_some(),
                barrier: r.is_barrier(),
                warnings: r.warnings.iter().map(warning).collect(),
            })
            .collect::<Vec<_>>();
        // La búsqueda no se registra: solo la página y cuántas filas devuelve.
        tracing::trace!(
            event_name = "import.review_page",
            page,
            count = rows.len(),
            "Página de revisión preparada"
        );
        self.screen = Screen::Import {
            page,
            total: import.records().len(),
            profile: import.profile().token(),
            date_order: import.date_order().map(|order| order.token()),
            date_by_person: import.date_order_by_person(),
            date_question: import.date_question(),
            rows,
        };
        Ok(())
    }
    fn finish_export(&mut self, result: ExportResult) -> Result<(), Failure> {
        // Solo una palabra fija por variante: llevan identificadores dentro.
        match &result {
            ExportResult::Cancelled => tracing::info!(
                event_name = "delivery.export_result",
                result = "cancelled",
                "Exportación cancelada; no se ha creado un archivo"
            ),
            ExportResult::Denied => tracing::info!(
                event_name = "delivery.export_result",
                result = "denied",
                "Petición denegada; no se ha creado respuesta"
            ),
            ExportResult::Written { .. } => tracing::info!(
                event_name = "delivery.export_result",
                result = "written",
                "Archivo de intercambio creado"
            ),
            ExportResult::Pending { .. } => tracing::warn!(
                event_name = "delivery.export_result",
                result = "pending",
                "Exportación sin confirmar; puede repetirse desde las salidas"
            ),
            ExportResult::Reserved { .. } => tracing::info!(
                event_name = "delivery.export_result",
                result = "reserved",
                "Salida reservada sin archivo para mostrarla como códigos"
            ),
        }
        match result {
            ExportResult::Cancelled => {
                self.message = "Cancelado. No se ha creado un archivo".into();
                self.ticket = None;
                self.list(0)?;
            }
            ExportResult::Denied => {
                self.message =
                    "Petición denegada solo en este dispositivo. No se ha creado respuesta".into();
                self.open_case(self.id()?)?;
            }
            ExportResult::Written { receipt_id, .. } => {
                self.message =
                    "Archivo creado. Envíalo por un canal privado. Esto no confirma su recepción"
                        .into();
                self.draft = None;
                self.open_case(receipt_id)?;
            }
            ExportResult::Pending { receipt_id, .. } => {
                self.message="El archivo podría haberse guardado. Puedes repetir la exportación desde las salidas".into();
                self.draft = None;
                self.open_case(receipt_id)?;
            }
            ExportResult::Reserved {
                receipt_id,
                operation_id,
            } => {
                self.draft = None;
                // Si algo impide dibujarla, la salida sigue en el expediente.
                self.open_case(receipt_id.clone())?;
                self.show_codes(receipt_id, &operation_id)?;
            }
        }
        Ok(())
    }
    /// Muestra como códigos los bytes exactos de una salida ya reservada.
    fn show_codes(&mut self, id: String, operation: &str) -> Result<(), Failure> {
        let bytes = self.vault()?.outbox(&id, operation)?;
        let frames = codes::matrices(&bytes)?;
        let kind = match read_document(Document::Envelope, &bytes)?["kind"].as_str() {
            Some("request") => "request",
            Some("initial") => "initial",
            Some("grant") => "grant",
            _ => return Err(fail("UI_DOCUMENT", "Formato incompatible")),
        };
        tracing::info!(
            event_name = "codes.shown",
            kind,
            count = frames.len(),
            bytes = bytes.len(),
            "Salida mostrada como códigos; no se ha escrito un archivo"
        );
        self.current = Some(id);
        self.ticket = None;
        self.message = "Muestra estos códigos a la cámara del otro equipo. No se ha escrito ningún archivo y esto no confirma su recepción".into();
        self.screen = Screen::Codes {
            kind: kind.into(),
            bytes: bytes.len(),
            frames,
        };
        Ok(())
    }
    /// Cierra el lector y vuelve al expediente abierto o a la lista.
    fn leave_scan(&mut self) -> Result<(), Failure> {
        self.scan = None;
        match self.current.clone() {
            Some(id) => self.open_case(id),
            None => self.list(0),
        }
    }
    /// Una imagen de la cámara: busca códigos, incorpora las tramas y, con el
    /// envío completo, lo abre igual que un archivo elegido en el diálogo.
    fn scan_frame(&mut self, width: usize, height: usize, luma: &str) -> Result<(), Failure> {
        use base64::{Engine, prelude::BASE64_STANDARD};
        self.vault()?;
        if self.scan.is_none() {
            if matches!(self.screen, Screen::Scan { .. }) {
                self.leave_scan()?;
            }
            return Err(fail("UI_STATE", "Abre de nuevo el lector de códigos"));
        }
        if luma.len() > codes::MAX_PIXELS.div_ceil(3) * 4 {
            return Err(CodeError::Image.into());
        }
        let luma = BASE64_STANDARD.decode(luma).map_err(|_| CodeError::Image)?;
        let mut rejected = None;
        for content in codes::read_image(width, height, &luma)? {
            let Some(scan) = self.scan.as_mut() else {
                break;
            };
            match scan.assembler.push(&content) {
                Ok(Progress::Partial { received, total }) => {
                    self.screen = Screen::Scan { received, total };
                }
                Ok(Progress::Complete(bytes)) => {
                    tracing::info!(
                        event_name = "codes.received",
                        bytes = bytes.len(),
                        "Envío por códigos completo; pasa a la comprobación habitual"
                    );
                    self.message = "Códigos leídos. La cámara se ha cerrado".into();
                    self.leave_scan()?;
                    return self.open_exchange(bytes);
                }
                Err(error) => {
                    if error == CodeError::Digest {
                        self.screen = Screen::Scan {
                            received: 0,
                            total: 0,
                        };
                    }
                    rejected = Some(error);
                }
            }
        }
        if let Some(error) = rejected {
            if let Some(scan) = self.scan.as_mut()
                && !scan.rejected.contains(&error)
            {
                scan.rejected.push(error);
                tracing::warn!(
                    event_name = "codes.frame_rejected",
                    error_code = error.code(),
                    "Código leído y rechazado; la lectura continúa"
                );
            }
            return Err(error.into());
        }
        Ok(())
    }
    /// Bytes de un archivo de intercambio, vengan del diálogo o de la cámara:
    /// las mismas comprobaciones y la misma vista de decisión.
    fn open_exchange(&mut self, bytes: Vec<u8>) -> Result<(), Failure> {
        let envelope = read_document(Document::Envelope, &bytes)?;
        let kind = envelope["kind"]
            .as_str()
            .ok_or_else(|| fail("UI_DOCUMENT", "Formato incompatible"))?;
        // El tipo viene del archivo: solo se registra como palabra fija.
        let kind_token = match kind {
            "request" => "request",
            "initial" => "initial",
            "grant" => "grant",
            _ => "other",
        };
        let source = self.mode == Some(DesktopMode::Source);
        let size = bytes.len();
        if source != (kind_token == "request") || kind_token == "other" {
            tracing::warn!(
                event_name = "exchange.kind_rejected",
                mode = mode_token(self.mode),
                kind = kind_token,
                bytes = bytes.len(),
                "El tipo de archivo no corresponde a este modo"
            );
        }
        if self.mode == Some(DesktopMode::Source) {
            self.role(DesktopMode::Source)?;
            if kind != "request" {
                return Err(fail(
                    "UI_EXCHANGE_KIND",
                    "En este modo solo se abren peticiones",
                ));
            }
            let id = envelope["receiptId"]
                .as_str()
                .ok_or_else(|| fail("UI_DOCUMENT", "Referencia inválida"))?
                .to_owned();
            let source = self.vault()?.load_source(&id)?;
            let preview = source.preview_request(&bytes)?;
            let view = Self::source_preview(&source, &preview, "grant");
            self.current = Some(id.clone());
            self.show_ticket(Pending::Grant { id, preview }, view);
        } else {
            self.role(DesktopMode::Viewer)?;
            let (id, positions, initial) = if kind == "initial" {
                let verified = verify_initial(&bytes)?;
                (verified.receipt_id().to_owned(), verified.positions(), true)
            } else if kind == "grant" {
                let (_, payload) = read_compact(
                    envelope["delivery"]
                        .as_str()
                        .ok_or_else(|| fail("UI_DOCUMENT", "Entrega inválida"))?,
                )?;
                let payload = read_document(Document::Delivery, &payload)?;
                let id = payload["receiptId"]
                    .as_str()
                    .ok_or_else(|| fail("UI_DOCUMENT", "Referencia inválida"))?
                    .to_owned();
                let mut candidate = self.vault()?.load_viewer(&id)?;
                // Candidato desechable: mismas comprobaciones, sin
                // anunciar una incorporación que no se guarda.
                candidate.preview_delivery(&bytes)?;
                let positions = payload["slots"]
                    .as_array()
                    .ok_or_else(|| fail("UI_DOCUMENT", "Posiciones inválidas"))?
                    .iter()
                    .map(|n| n.as_u64().unwrap_or(0) as u16)
                    .collect();
                (id, positions, false)
            } else {
                return Err(fail(
                    "UI_EXCHANGE_KIND",
                    "En este modo solo se abren entregas o ampliaciones",
                ));
            };
            let view = PreviewView {
                exposure: None,
                id: String::new(),
                purpose: "delivery".into(),
                receipt_id: id.clone(),
                label: None,
                lines: Vec::new(),
                cumulative: Vec::new(),
                positions,
                all_visible: false,
                previously_denied: false,
            };
            self.show_ticket(Pending::Delivery { id, bytes, initial }, view);
        }
        // Solo tras superar el modo y las comprobaciones: el archivo
        // queda a la espera de la decisión, sin aceptar todavía.
        tracing::info!(
            event_name = "exchange.opened",
            mode = mode_token(self.mode),
            kind = kind_token,
            bytes = size,
            "Archivo de intercambio comprobado; pendiente de decisión"
        );
        Ok(())
    }
    fn handle(&mut self, action: Action, dialogs: &dyn Dialogs) -> Result<(), Failure> {
        // Cualquier otra acción cierra el lector: no sobrevive a un cambio de pantalla.
        if !action.is_polling() && !matches!(action, Action::ScanCancel {} | Action::ScanStart {}) {
            self.scan = None;
            if matches!(self.screen, Screen::Scan { .. }) && self.vault.is_some() {
                self.leave_scan()?;
            }
        }
        match action {
            Action::Status {} => {}
            Action::Interact {} => {
                self.vault()?;
            }
            Action::Home {} => {
                self.lock();
                self.mode = None;
                self.screen = Screen::Home {};
            }
            Action::Lock {} => self.lock(),
            Action::SelectMode { mode } => {
                self.lock();
                self.mode = Some(mode);
                tracing::info!(
                    event_name = "session.select_mode",
                    mode = mode_token(self.mode),
                    "Modo seleccionado"
                );
                self.screen = Screen::Unlock {
                    exists: self.path()?.exists(),
                };
            }
            Action::Unlock {
                phrase,
                confirmation,
            } => {
                let phrase = Zeroizing::new(phrase);
                let confirmation = confirmation.map(Zeroizing::new);
                if self.vault.is_some() {
                    return Err(fail("UI_STATE", "Bloquea el almacén antes de abrir otro"));
                }
                crate::privacy::directory(&self.root).map_err(|_| {
                    fail("UI_DIRECTORY", "No se puede preparar el directorio privado")
                })?;
                let path = self.path()?;
                let mode = self
                    .mode
                    .ok_or_else(|| fail("UI_MODE", "Elige un modo"))?
                    .core();
                tracing::debug!(
                    event_name = "vault.unlock_requested",
                    mode = mode_token(self.mode),
                    step = if path.exists() { "unlock" } else { "create" },
                    "Apertura del almacén solicitada"
                );
                self.vault = Some(if path.exists() {
                    duress::unlock(&self.root, mode, phrase)?
                } else {
                    let vault = Vault::create(
                        &path,
                        mode,
                        phrase,
                        confirmation.ok_or_else(|| {
                            fail("UI_CONFIRMATION", "Repite la frase para crear el almacén")
                        })?,
                    )?;
                    // Si falla, el almacén funciona igual y el registro se
                    // repone en el siguiente desbloqueo.
                    let _ = duress::clear(&path);
                    vault
                });
                self.message = "Almacén abierto. La frase no tiene recuperación remota".into();
                self.list(0)?;
            }
            Action::List { page } => self.list(page)?,
            Action::OpenCase { id } => self.open_case(id)?,
            Action::Import {} => {
                self.role(DesktopMode::Source)?;
                let path = dialogs.open(true);
                tracing::info!(
                    event_name = "import.started",
                    result = if path.is_some() {
                        "selected"
                    } else {
                        "cancelled"
                    },
                    "Importación de una conversación iniciada"
                );
                self.vault()?;
                if let Some(path) = path {
                    let import = app::read_transcript(&path)?;
                    self.import = Some(import);
                    self.range = None;
                    self.draft = None;
                    self.ticket = None;
                    self.review_page(0, "")?;
                }
            }
            Action::ReviewPage { page, query } => self.review_page(page, &query)?,
            Action::MarkBarrier { record } => {
                self.role(DesktopMode::Source)?;
                self.import
                    .as_mut()
                    .ok_or_else(|| fail("UI_STATE", "Importa una conversación"))?
                    .mark_barrier(record)?;
                self.range = None;
                self.ticket = None;
                self.review_page(0, "")?;
            }
            Action::SetDateOrder { day_first } => {
                self.role(DesktopMode::Source)?;
                self.import
                    .as_mut()
                    .ok_or_else(|| fail("UI_STATE", "Importa una conversación"))?
                    .set_date_order(day_first)?;
                self.range = None;
                self.ticket = None;
                self.review_page(0, "")?;
            }
            Action::PrepareRange { start, end } => {
                self.role(DesktopMode::Source)?;
                self.range = None;
                self.ticket = None;
                self.draft = None;
                let review = self
                    .import
                    .as_mut()
                    .ok_or_else(|| fail("UI_STATE", "Importa una conversación"))?
                    .review_range(start, end)?;
                self.screen = Screen::Range {
                    lines: private_lines(review.rows()),
                    warnings: review.warnings().iter().map(warning).collect(),
                };
                self.range = Some(review);
            }
            Action::AcceptRange {
                boundaries,
                participants,
                warnings,
            } => {
                self.role(DesktopMode::Source)?;
                if !(boundaries && participants && warnings) {
                    return Err(fail(
                        "UI_CONFIRMATION",
                        "Confirma los límites, participantes y advertencias",
                    ));
                }
                let review = self
                    .range
                    .take()
                    .ok_or_else(|| fail("UI_STATE", "Revisa el tramo"))?;
                let import = self
                    .import
                    .take()
                    .ok_or_else(|| fail("UI_STATE", "Importa una conversación"))?;
                let rows = import.accept(review, boundaries, participants, warnings)?;
                tracing::info!(
                    event_name = "import.range_accepted",
                    rows = rows.len(),
                    "Tramo aceptado y congelado como borrador"
                );
                self.screen = Screen::Draft {
                    lines: private_lines(&rows),
                };
                self.draft = Some(rows);
            }
            Action::PreviewInitial { label, slots } => {
                self.role(DesktopMode::Source)?;
                self.ticket = None;
                let source = SourceCase::new(
                    self.draft
                        .as_ref()
                        .ok_or_else(|| fail("UI_STATE", "Prepara un tramo"))?
                        .clone(),
                    label,
                )?;
                let preview = source.preview_initial(&slots)?;
                let view = Self::source_preview(&source, &preview, "initial");
                self.show_ticket(
                    Pending::Initial {
                        source: Box::new(source),
                        preview,
                    },
                    view,
                );
            }
            Action::Commit {
                preview_id,
                confirm_all,
                codes,
            } => {
                self.vault()?;
                let path = if codes {
                    None
                } else {
                    dialogs.save("entrega.slines")
                };
                self.vault()?;
                let output = output(codes, &path);
                let pending = self.ticket(&preview_id)?;
                let result = match pending {
                    Pending::Initial { source, preview } => {
                        self.role(DesktopMode::Source)?;
                        app::commit_initial(self.vault()?, *source, preview, output, confirm_all)?
                    }
                    Pending::Retry { id, operation } => {
                        app::retry_export(self.vault()?, &id, &operation, output)?
                    }
                    _ => return Err(fail("UI_TICKET", "La vista no corresponde a esta decisión")),
                };
                self.finish_export(result)?;
            }
            Action::ChooseExchange {} => {
                self.vault()?;
                let path = dialogs.open(false);
                self.vault()?;
                if path.is_none() {
                    tracing::debug!(
                        event_name = "exchange.dialog_cancelled",
                        mode = mode_token(self.mode),
                        "Selección de archivo de intercambio cancelada"
                    );
                }
                if let Some(path) = path {
                    let bytes = app::read_exchange(&path)?;
                    self.open_exchange(bytes)?;
                }
            }
            Action::CodesDone {} => {
                self.vault()?;
                if !matches!(self.screen, Screen::Codes { .. }) {
                    return Err(fail("UI_STATE", "No hay códigos en pantalla"));
                }
                self.message = "Códigos retirados. La salida sigue disponible en este expediente; mostrarla no confirma su recepción".into();
                self.open_case(self.id()?)?;
            }
            Action::ScanStart {} => {
                self.vault()?;
                self.ticket = None;
                self.scan = Some(Scan {
                    assembler: Assembler::new(),
                    rejected: Vec::new(),
                });
                tracing::info!(
                    event_name = "codes.scan_started",
                    mode = mode_token(self.mode),
                    "Lector de códigos abierto"
                );
                self.message =
                    "Apunta la cámara a los códigos del otro equipo. Las imágenes no se guardan"
                        .into();
                self.screen = Screen::Scan {
                    received: 0,
                    total: 0,
                };
            }
            Action::ScanFrame {
                width,
                height,
                luma,
            } => self.scan_frame(width, height, &luma)?,
            Action::ScanCancel {} => {
                self.vault()?;
                if self.scan.is_some() {
                    tracing::info!(
                        event_name = "codes.scan_cancelled",
                        "Lector de códigos cerrado sin completar un envío"
                    );
                }
                self.message = "Lectura cancelada. La cámara se ha cerrado".into();
                self.leave_scan()?;
            }
            Action::AcceptDelivery { preview_id } => {
                self.role(DesktopMode::Viewer)?;
                let Pending::Delivery { id, bytes, initial } = self.ticket(&preview_id)? else {
                    return Err(fail("UI_TICKET", "Revisa la entrega"));
                };
                let mut added = Vec::new();
                let mut applied = true;
                if initial {
                    app::accept_initial(self.vault()?, &bytes)?;
                    self.message="La firma coincide con la clave incluida. Todavía no has cotejado el recibo con la fuente".into();
                } else {
                    let result = app::accept_grant(self.vault()?, &id, &bytes)?;
                    if result == crate::ImportResult::Applied {
                        let envelope = read_document(Document::Envelope, &bytes)?;
                        let (_, payload) = read_compact(
                            envelope["delivery"]
                                .as_str()
                                .ok_or_else(|| fail("UI_DOCUMENT", "Entrega inválida"))?,
                        )?;
                        let payload = read_document(Document::Delivery, &payload)?;
                        added = payload["slots"]
                            .as_array()
                            .ok_or_else(|| fail("UI_DOCUMENT", "Posiciones inválidas"))?
                            .iter()
                            .map(|n| n.as_u64().unwrap_or(0) as u16)
                            .collect();
                        self.message =
                            format!("El mensaje {:02} coincide con el recibo inicial", added[0]);
                    } else {
                        applied = false;
                        self.message =
                            "Ya se había comprobado. No se ha modificado el expediente".into();
                    }
                }
                self.open_case(id)?;
                if let Screen::Case { case } = &mut self.screen {
                    // En la entrega inicial todo lo visible es nuevo.
                    let count = if initial {
                        case.lines
                            .iter()
                            .filter(|l| matches!(l, Line::Revealed { .. }))
                            .count()
                    } else {
                        added.len()
                    };
                    tracing::info!(
                        event_name = "delivery.accepted",
                        kind = if initial { "initial" } else { "grant" },
                        result = if applied {
                            "applied"
                        } else {
                            "already_applied"
                        },
                        count,
                        "Entrega incorporada al expediente"
                    );
                    case.new_positions = added;
                }
            }
            Action::Decide {
                preview_id,
                approve,
                confirm_all,
                codes,
            } => {
                self.role(DesktopMode::Source)?;
                let path = if approve && !codes {
                    dialogs.save("ampliacion.slines")
                } else {
                    None
                };
                self.vault()?;
                let Pending::Grant { id, preview } = self.ticket(&preview_id)? else {
                    return Err(fail("UI_TICKET", "Revisa la petición"));
                };
                let result = app::decide_request(
                    self.vault()?,
                    &id,
                    preview,
                    approve,
                    output(codes, &path),
                    confirm_all,
                )?;
                // Guardado cancelado: no hay decisión que anotar.
                if result != ExportResult::Cancelled {
                    tracing::info!(
                        event_name = "consent.decided",
                        approve,
                        "Decisión de la fuente sobre la petición registrada"
                    );
                }
                self.finish_export(result)?;
            }
            Action::Request { position, codes } => {
                self.role(DesktopMode::Viewer)?;
                let id = self.id()?;
                let path = if codes {
                    None
                } else {
                    dialogs.save("solicitud.slines")
                };
                self.vault()?;
                let result = app::make_request(self.vault()?, &id, position, output(codes, &path))?;
                // Guardado cancelado: no se ha creado ninguna petición.
                if result != ExportResult::Cancelled {
                    tracing::info!(
                        event_name = "request.created",
                        "Petición de ampliación creada"
                    );
                }
                self.finish_export(result)?;
            }
            Action::Compare { id } => {
                self.role(DesktopMode::Viewer)?;
                let case_id = self.id()?;
                let mut case = self.vault()?.load_viewer(&case_id)?;
                let result = case.compare_receipt(&id);
                self.vault()?.save_viewer(&case)?;
                self.open_case(case_id)?;
                match result {
                    Ok(()) => tracing::info!(
                        event_name = "receipt.compared",
                        result = "matched",
                        "El recibo coincide con el de la fuente"
                    ),
                    Err(_) => tracing::warn!(
                        event_name = "receipt.compared",
                        result = "mismatch",
                        "El recibo no coincide con el de la fuente"
                    ),
                }
                result?;
            }
            Action::CancelRequest { position } => {
                self.role(DesktopMode::Viewer)?;
                let id = self.id()?;
                let mut case = self.vault()?.load_viewer(&id)?;
                case.cancel_request(position)?;
                self.vault()?.save_viewer(&case)?;
                tracing::info!(
                    event_name = "request.cancelled",
                    "Petición pendiente cancelada"
                );
                self.open_case(id)?;
            }
            Action::ReactivateRequest { position } => {
                self.role(DesktopMode::Viewer)?;
                let id = self.id()?;
                let mut case = self.vault()?.load_viewer(&id)?;
                case.reactivate_request(position)?;
                self.vault()?.save_viewer(&case)?;
                tracing::info!(
                    event_name = "request.reactivated",
                    "Petición cancelada reactivada"
                );
                self.open_case(id)?;
            }
            Action::Retry { operation } => {
                let id = self.id()?;
                let bytes = self.vault()?.outbox(&id, &operation)?;
                // La salida la reservó este almacén: si no supera sus propias
                // comprobaciones es un fallo de integridad, anotado una vez.
                let mode = self.vault()?.mode();
                let envelope = read_document(Document::Envelope, &bytes)
                    .map_err(|e| app::outbox_mismatch(mode, "document", e))?;
                let (positions, lines) = if envelope["kind"] == "request" {
                    (
                        vec![envelope["slot"].as_u64().ok_or_else(|| {
                            app::outbox_mismatch(mode, "slot", crate::Error::Format);
                            fail("UI_DOCUMENT", "Posición inválida")
                        })? as u16],
                        Vec::new(),
                    )
                } else {
                    let source = self.vault()?.load_source(&id)?;
                    let key =
                        read_document(Document::Envelope, &source.retry_export(None)?)?["key"]
                            .take();
                    let verified = {
                        let _stored = crate::viewer::stored_scope();
                        crate::viewer::verify(&envelope, &key)
                    }
                    .map_err(|e| app::outbox_mismatch(mode, "verify", e))?;
                    let positions = verified.positions();
                    let lines = source
                        .private_lines()
                        .iter()
                        .enumerate()
                        .map(|(i, r)| {
                            let position = i as u16 + 1;
                            if positions.contains(&position) {
                                Line::Revealed {
                                    position,
                                    alias: r.alias.clone(),
                                    text: r.text.clone(),
                                }
                            } else {
                                Line::Private { position }
                            }
                        })
                        .collect();
                    (positions, lines)
                };
                self.show_ticket(
                    Pending::Retry {
                        id: id.clone(),
                        operation,
                    },
                    PreviewView {
                        exposure: None,
                        id: String::new(),
                        purpose: "retry".into(),
                        receipt_id: id,
                        label: None,
                        cumulative: lines.clone(),
                        lines,
                        positions,
                        all_visible: false,
                        previously_denied: false,
                    },
                );
            }
            Action::Delete { confirmed } => {
                let id = self.id()?;
                self.vault()?.delete_case(&id, confirmed)?;
                // El almacén anuncia el borrado real; aquí solo el paso de la vista.
                tracing::debug!(
                    event_name = "case.deleted",
                    confirmed,
                    "Expediente eliminado de este almacén"
                );
                self.message="Expediente eliminado solo de este almacén. Las copias compartidas permanecen fuera de tu control".into();
                self.list(0)?;
            }
            Action::ShareAgain {} => {
                self.role(DesktopMode::Source)?;
                let id = self.id()?;
                let rows = self.vault()?.load_source(&id)?.private_lines().to_vec();
                self.draft = Some(rows.clone());
                self.ticket = None;
                self.screen = Screen::Draft {
                    lines: private_lines(&rows),
                };
            }
            Action::Panic { scope, confirmed } => {
                if !confirmed {
                    tracing::warn!(
                        event_name = "vault.wipe_refused",
                        confirmed,
                        "Borrado de pánico sin confirmación: no se ha borrado nada"
                    );
                    return Err(fail(
                        "UI_CONFIRMATION",
                        "Confirma el borrado para continuar",
                    ));
                }
                let targets = match scope {
                    WipeScope::All => duress::MODES.to_vec(),
                    WipeScope::Current => vec![
                        self.mode
                            .ok_or_else(|| fail("UI_MODE", "Elige un modo"))?
                            .core(),
                    ],
                };
                // Primero se cierra el almacén y se vacía la memoria; después, el disco.
                self.lock();
                self.mode = None;
                self.screen = Screen::Home {};
                self.message.clear();
                let mut outcome = Ok(());
                for target in targets {
                    match duress::destroy_store(&self.root.join(duress::store_name(target))) {
                        Ok(()) => {}
                        // El fallo más grave decide el aviso.
                        Err(VaultError::WipeResidue) if outcome.is_err() => {}
                        Err(error) => outcome = Err(error),
                    }
                }
                outcome?;
                if scope == WipeScope::All {
                    // Solo desaparece si queda vacía; lo ajeno no se toca.
                    let _ = std::fs::remove_dir(&self.root);
                }
                tracing::info!(event_name = "vault.wiped", "Borrado de pánico completado");
            }
            Action::SetDuress {
                current,
                phrase,
                confirmation,
            } => {
                let current = Zeroizing::new(current);
                let phrase = Zeroizing::new(phrase);
                let confirmation = Zeroizing::new(confirmation);
                self.vault()?;
                duress::configure(&self.path()?, &current, &phrase, &confirmation)?;
                self.message = "Frase de coacción guardada. Si alguien te obliga a abrir este modo, escríbela en lugar de la tuya".into();
            }
            Action::ClearDuress {} => {
                self.vault()?;
                duress::clear(&self.path()?)?;
                self.message = "Este modo ya no tiene frase de coacción".into();
            }
            Action::Discard {} => {
                self.import = None;
                self.range = None;
                self.draft = None;
                self.ticket = None;
                self.list(0)?;
            }
            Action::Demo {} => {
                self.lock();
                self.mode = None;
                let mut source = SourceCase::new(
                    vec![
                        FrozenLine {
                            alias: "A".into(),
                            text: "La cita es el martes.".into(),
                        },
                        FrozenLine {
                            alias: "A".into(),
                            text: "Voy a denunciar el vertido.".into(),
                        },
                        FrozenLine {
                            alias: "B".into(),
                            text: "Si haces eso, no vuelvas mañana.".into(),
                        },
                    ],
                    "Ejemplo ficticio".into(),
                )?;
                let initial = source
                    .decide(source.preview_initial(&[3])?, true, false)?
                    .ok_or_else(|| fail("DEMO_INTERNAL", "No se pudo crear el ejemplo"))?;
                let viewer = ViewerCase::open(verify_initial(&initial)?)?;
                self.screen = Screen::Demo {
                    receipt_id: viewer.receipt_id().into(),
                    exposure: Exposure::from_lines(
                        &viewer
                            .visible_lines()
                            .into_iter()
                            .map(Line::from)
                            .collect::<Vec<_>>(),
                    ),
                    files: None,
                    stage: 0,
                    lines: viewer.visible_lines().into_iter().map(Line::from).collect(),
                };
                self.demo = Some(Demo {
                    files: vec![String::from_utf8(initial).map_err(demo_internal)?],
                    source,
                    viewer,
                    request: None,
                    stage: 0,
                });
                self.message = "Conversación ficticia en memoria. No se guarda ni exporta".into();
                tracing::info!(
                    event_name = "demo.started",
                    "Demostración ficticia iniciada en memoria"
                );
            }
            Action::DemoRecipient {} => {
                let demo = self
                    .demo
                    .as_ref()
                    .ok_or_else(|| fail("UI_STATE", "Abre el ejemplo ficticio"))?;
                let Screen::Demo { files, .. } = &mut self.screen else {
                    return Err(fail("UI_STATE", "Abre el ejemplo ficticio"));
                };
                let mut known = demo.files.clone();
                if let Some(request) = &demo.request {
                    known.push(String::from_utf8(request.clone()).map_err(demo_internal)?);
                }
                tracing::debug!(
                    event_name = "demo.recipient",
                    count = known.len(),
                    "Archivos del destinatario ficticio mostrados"
                );
                *files = Some(known);
            }
            Action::DemoCheck { different_receipt } => {
                use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD as B64};
                let demo = self
                    .demo
                    .as_mut()
                    .ok_or_else(|| fail("UI_STATE", "Abre el ejemplo ficticio"))?;
                if demo.stage != 2 {
                    return Err(fail("UI_STATE", "Autoriza primero el contexto ficticio"));
                }
                let bytes = if different_receipt {
                    let mut other = SourceCase::new(
                        demo.source.private_lines().to_vec(),
                        "Otro destinatario ficticio".into(),
                    )?;
                    other
                        .decide(other.preview_initial(&[3])?, true, false)?
                        .ok_or_else(|| fail("DEMO_INTERNAL", "Entrega ausente"))?
                } else {
                    // Se modifica el texto divulgado sin volver a firmar la copia sintética.
                    let mut envelope = read_document(
                        Document::Envelope,
                        demo.files
                            .last()
                            .ok_or_else(|| fail("DEMO_INTERNAL", "Entrega ausente"))?
                            .as_bytes(),
                    )?;
                    let delivery = envelope["delivery"]
                        .as_str()
                        .ok_or_else(|| fail("UI_DOCUMENT", "Entrega inválida"))?;
                    let (_, payload) = read_compact(delivery)?;
                    let mut payload = read_document(Document::Delivery, &payload)?;
                    let mut parts: Vec<String> = payload["presentation"]
                        .as_str()
                        .ok_or_else(|| fail("DEMO_INTERNAL", "Presentación inválida"))?
                        .split('~')
                        .map(str::to_owned)
                        .collect();
                    let mut disclosure: serde_json::Value =
                        serde_json::from_slice(&B64.decode(&parts[1]).map_err(demo_internal)?)
                            .map_err(demo_internal)?;
                    disclosure[2]["text"] = "Texto ficticio cambiado después de firmar".into();
                    parts[1] = B64.encode(serde_json::to_vec(&disclosure).map_err(demo_internal)?);
                    payload["presentation"] = parts.join("~").into();
                    let mut compact: Vec<String> = delivery.split('.').map(str::to_owned).collect();
                    compact[1] = B64.encode(serde_json::to_vec(&payload).map_err(demo_internal)?);
                    envelope["delivery"] = compact.join(".").into();
                    serde_json::to_vec(&envelope).map_err(demo_internal)?
                };
                let before = demo.viewer.snapshot()?;
                let result = demo.viewer.incorporate(&bytes);
                if result.is_ok() || *before != *demo.viewer.snapshot()? {
                    tracing::error!(
                        event_name = "demo.verifier_accepted_tampered",
                        kind = if different_receipt {
                            "other_receipt"
                        } else {
                            "tampered"
                        },
                        "El verificador aceptó una copia que debía rechazar"
                    );
                    return Err(fail(
                        "DEMO_VERIFIER",
                        "El ensayo no ha conservado la lectura válida",
                    ));
                }
                self.message = if different_receipt {
                    "El verificador rechazó el otro recibo. Se conserva la última lectura válida y su referencia"
                } else {
                    "El verificador rechazó la copia modificada. Se conserva la última lectura válida. Los cambios anteriores a la primera firma quedan fuera de esta comprobación"
                }.into();
                tracing::debug!(
                    event_name = "demo.check",
                    kind = if different_receipt {
                        "other_receipt"
                    } else {
                        "tampered"
                    },
                    result = "rejected",
                    "El verificador rechazó la copia de ensayo"
                );
                if let Screen::Demo { files, .. } = &mut self.screen {
                    *files = None;
                }
            }
            Action::DemoStep { approve } => {
                let demo = self
                    .demo
                    .as_mut()
                    .ok_or_else(|| fail("UI_STATE", "Abre el ejemplo ficticio"))?;
                if demo.stage == 0 {
                    demo.request = Some(demo.viewer.make_request(2)?);
                    demo.stage = 1;
                    let preview = demo.source.preview_request(
                        demo.request
                            .as_ref()
                            .ok_or_else(|| fail("DEMO_INTERNAL", "Petición ausente"))?,
                    )?;
                    self.screen = Screen::Demo {
                        receipt_id: demo.viewer.receipt_id().into(),
                        exposure: Exposure::from_lines(
                            &Self::source_preview(&demo.source, &preview, "grant").cumulative,
                        ),
                        files: None,
                        stage: 1,
                        lines: Self::source_preview(&demo.source, &preview, "grant").cumulative,
                    };
                } else if demo.stage == 1 {
                    let preview = demo.source.preview_request(
                        demo.request
                            .as_ref()
                            .ok_or_else(|| fail("DEMO_INTERNAL", "Petición ausente"))?,
                    )?;
                    let grant = demo.source.decide(preview, approve, false)?;
                    if let Some(grant) = grant {
                        demo.viewer.incorporate(&grant)?;
                        demo.files
                            .push(String::from_utf8(grant).map_err(demo_internal)?);
                        demo.stage = 2;
                        self.message =
                            "La ampliación conserva el mismo recibo inicial. Solo se añade 02"
                                .into();
                    } else {
                        demo.stage = 0;
                        self.message = "Decisión local de la fuente: no se ha creado ninguna respuesta. El mensaje 02 sigue privado".into();
                    }
                    self.screen = Screen::Demo {
                        receipt_id: demo.viewer.receipt_id().into(),
                        exposure: Exposure::from_lines(
                            &demo
                                .viewer
                                .visible_lines()
                                .into_iter()
                                .map(Line::from)
                                .collect::<Vec<_>>(),
                        ),
                        files: None,
                        stage: demo.stage,
                        lines: demo
                            .viewer
                            .visible_lines()
                            .into_iter()
                            .map(Line::from)
                            .collect(),
                    };
                }
                tracing::debug!(
                    event_name = "demo.step",
                    stage = demo.stage,
                    approve,
                    "Paso del ejemplo ficticio"
                );
            }
        }
        Ok(())
    }
}
fn warning(w: &Warning) -> String {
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::{cell::RefCell, collections::VecDeque};
    struct Dialog {
        open: RefCell<VecDeque<PathBuf>>,
        save: RefCell<VecDeque<PathBuf>>,
    }
    impl Dialogs for Dialog {
        fn open(&self, _: bool) -> Option<PathBuf> {
            self.open.borrow_mut().pop_front()
        }
        fn save(&self, _: &str) -> Option<PathBuf> {
            self.save.borrow_mut().pop_front()
        }
    }
    fn dialogs() -> Dialog {
        Dialog {
            open: RefCell::new(VecDeque::new()),
            save: RefCell::new(VecDeque::new()),
        }
    }
    fn run(c: &mut Controller, a: Action, d: &Dialog) -> View {
        let v = c.dispatch(a, d);
        assert!(v.error.is_none(), "{}", v.error.as_deref().unwrap_or(""));
        v
    }
    fn unlock(c: &mut Controller, mode: DesktopMode, d: &Dialog) {
        run(c, Action::SelectMode { mode }, d);
        run(
            c,
            Action::Unlock {
                phrase: "frase sintética de pruebas desktop".into(),
                confirmation: Some("frase sintética de pruebas desktop".into()),
            },
            d,
        );
    }
    fn preview_id(v: View) -> String {
        let Screen::Preview { preview } = v.screen else {
            panic!("Vista de consentimiento")
        };
        preview.id
    }
    #[test]
    fn v22_v27_role_mode_and_inactivity_clear_private_views() {
        let _serial = crate::vault::TEST_LOCK.lock().unwrap();
        let temp = tempfile::tempdir().unwrap();
        let d = dialogs();
        let mut c = Controller::new(temp.path().join("vaults"));
        unlock(&mut c, DesktopMode::Viewer, &d);
        assert!(c.dispatch(Action::Import {}, &d).error.is_some());
        c.last_activity = SystemTime::now() - Duration::from_secs(301);
        assert!(c.view().locked);
        unlock(&mut c, DesktopMode::Source, &d);
        c.draft = Some(vec![FrozenLine {
            alias: "A".into(),
            text: "PRIVATE_SENTINEL".into(),
        }]);
        c.screen = Screen::Draft {
            lines: private_lines(c.draft.as_ref().unwrap()),
        };
        run(
            &mut c,
            Action::SelectMode {
                mode: DesktopMode::Viewer,
            },
            &d,
        );
        assert!(
            !serde_json::to_string(&c.view())
                .unwrap()
                .contains("PRIVATE_SENTINEL")
        );
        assert!(c.draft.is_none());
        assert!(c.vault.is_none());
        assert!(serde_json::from_str::<Action>(r#"{"type":"import","path":"forbidden"}"#).is_err());
    }
    #[test]
    fn imp_desktop_date_question_error_codes_and_detected_source() {
        let _serial = crate::vault::TEST_LOCK.lock().unwrap();
        let temp = tempfile::tempdir().unwrap();
        let d = dialogs();
        let mut c = Controller::new(temp.path().join("vaults"));
        unlock(&mut c, DesktopMode::Source, &d);
        let file = |name: &str, bytes: &[u8]| {
            let path = temp.path().join(name);
            std::fs::write(&path, bytes).unwrap();
            path
        };
        // Archivo sin prueba del orden de fecha: se pregunta antes de revisar.
        d.open.borrow_mut().push_back(file(
            "ambigua.txt",
            include_bytes!("../../../examples/whatsapp/fecha-ambigua.txt"),
        ));
        let v = run(&mut c, Action::Import {}, &d);
        assert!(matches!(
            v.screen,
            Screen::Import {
                profile: "android",
                date_order: None,
                date_by_person: false,
                date_question: Some((3, 4)),
                ..
            }
        ));
        assert_eq!(v.error_code, None);
        let v = c.dispatch(Action::PrepareRange { start: 2, end: 4 }, &d);
        assert_eq!(v.error_code, Some("IMP_DATE_ORDER"));
        assert_eq!(v.error.as_deref(), Some(ImportError::DateOrder.message()));
        assert!(matches!(v.screen, Screen::Import { .. }));
        let v = run(&mut c, Action::SetDateOrder { day_first: false }, &d);
        assert!(matches!(
            v.screen,
            Screen::Import {
                date_order: Some("month_day"),
                date_by_person: true,
                date_question: Some((3, 4)),
                ..
            }
        ));
        let v = run(&mut c, Action::PrepareRange { start: 2, end: 4 }, &d);
        let Screen::Range { warnings, .. } = v.screen else {
            panic!("Revisión del tramo")
        };
        assert!(warnings.iter().any(|w| w.starts_with("Fecha ambigua")));
        // Archivo no reconocido: código estable, frase clara y nada guardado.
        for (name, bytes, code) in [
            (
                "compra.txt",
                include_bytes!("../../../examples/whatsapp/no-reconocido.txt").as_slice(),
                "IMP_HEADER",
            ),
            ("roto.txt", b"\xff\xfe".as_slice(), "IMP_ENCODING"),
            ("chat.zip", b"PK".as_slice(), "IMP_INPUT"),
            (
                "cuenta.json",
                include_bytes!("../../../examples/telegram/cuenta-completa.json").as_slice(),
                "IMP_JSON",
            ),
        ] {
            d.open.borrow_mut().push_back(file(name, bytes));
            let v = c.dispatch(Action::Import {}, &d);
            assert_eq!(v.error_code, Some(code), "{name}");
            let message = v.error.unwrap();
            assert!(
                !message.contains("IMP_") && !message.contains(name),
                "{name}"
            );
        }
        assert!(c.vault.as_ref().unwrap().list_cases(0).unwrap().is_empty());
        // Telegram se detecta por el archivo elegido, sin preguntar la fuente.
        d.open.borrow_mut().push_back(file(
            "result.JSON",
            include_bytes!("../../../examples/telegram/result.json"),
        ));
        let v = run(&mut c, Action::Import {}, &d);
        let Screen::Import {
            profile,
            date_order,
            date_question,
            total,
            rows,
            ..
        } = v.screen
        else {
            panic!("Revisión de la importación")
        };
        assert_eq!(
            (profile, date_order, date_question, total),
            ("telegram", Some("year_first"), None, 9)
        );
        assert!(rows[0].barrier && rows[4].barrier && !rows[1].barrier);
        assert!(
            rows[5]
                .warnings
                .iter()
                .any(|w| w.starts_with("Mensaje editado"))
        );
        assert!(
            rows[6]
                .warnings
                .iter()
                .any(|w| w.starts_with("Mensaje reenviado"))
        );
        let v = run(&mut c, Action::PrepareRange { start: 2, end: 4 }, &d);
        let Screen::Range { lines, .. } = v.screen else {
            panic!("Revisión del tramo")
        };
        assert_eq!(lines.len(), 3);
    }
    #[test]
    fn v02_v05_v15_desktop_controller_full_flow_and_minimal_projections() {
        let _serial = crate::vault::TEST_LOCK.lock().unwrap();
        let temp = tempfile::tempdir().unwrap();
        let d = dialogs();
        let mut c = Controller::new(temp.path().join("vaults"));
        unlock(&mut c, DesktopMode::Source, &d);
        c.import = Some(
            ImportSession::parse(include_bytes!("../../../examples/whatsapp/android.txt")).unwrap(),
        );
        run(&mut c, Action::PrepareRange { start: 2, end: 4 }, &d);
        run(
            &mut c,
            Action::AcceptRange {
                boundaries: true,
                participants: true,
                warnings: true,
            },
            &d,
        );
        let ticket = preview_id(run(
            &mut c,
            Action::PreviewInitial {
                label: "Redacción ficticia".into(),
                slots: vec![3],
            },
            &d,
        ));
        let initial = temp.path().join("initial.slines");
        d.save.borrow_mut().push_back(initial.clone());
        let v = run(
            &mut c,
            Action::Commit {
                preview_id: ticket.clone(),
                confirm_all: false,
                codes: false,
            },
            &d,
        );
        let Screen::Case { case } = v.screen else {
            panic!("Caso guardado")
        };
        let id = case.receipt_id;
        assert!(
            c.dispatch(
                Action::Commit {
                    preview_id: ticket,
                    confirm_all: false,
                    codes: false
                },
                &d
            )
            .error
            .is_some()
        );
        unlock(&mut c, DesktopMode::Viewer, &d);
        d.open.borrow_mut().push_back(initial);
        let v = run(&mut c, Action::ChooseExchange {}, &d);
        let json = serde_json::to_string(&v).unwrap();
        assert!(!json.contains("Si haces"));
        assert!(!json.contains("La cita"));
        let ticket = preview_id(v);
        let v = run(&mut c, Action::AcceptDelivery { preview_id: ticket }, &d);
        let json = serde_json::to_string(&v).unwrap();
        assert!(json.contains("Si haces"));
        assert!(!json.contains("La cita"));
        assert!(!json.contains("Iris"));
        let request = temp.path().join("request.slines");
        d.save.borrow_mut().push_back(request.clone());
        run(
            &mut c,
            Action::Request {
                position: 2,
                codes: false,
            },
            &d,
        );
        run(&mut c, Action::CancelRequest { position: 2 }, &d);
        run(&mut c, Action::ReactivateRequest { position: 2 }, &d);
        unlock(&mut c, DesktopMode::Source, &d);
        d.open.borrow_mut().push_back(request);
        let ticket = preview_id(run(&mut c, Action::ChooseExchange {}, &d));
        let grant = temp.path().join("grant.slines");
        d.save.borrow_mut().push_back(grant.clone());
        run(
            &mut c,
            Action::Decide {
                preview_id: ticket,
                approve: true,
                confirm_all: false,
                codes: false,
            },
            &d,
        );
        unlock(&mut c, DesktopMode::Viewer, &d);
        run(&mut c, Action::OpenCase { id: id.clone() }, &d);
        d.open.borrow_mut().push_back(grant);
        let ticket = preview_id(run(&mut c, Action::ChooseExchange {}, &d));
        let v = run(&mut c, Action::AcceptDelivery { preview_id: ticket }, &d);
        let json = serde_json::to_string(&v).unwrap();
        assert!(json.contains("Voy a denunciar"));
        assert!(!json.contains("La cita"));
        run(&mut c, Action::Lock {}, &d);
        assert!(
            !serde_json::to_string(&c.view())
                .unwrap()
                .contains("Voy a denunciar")
        );
    }
    #[test]
    fn v18_preview_expiry_and_demo_use_real_verifier_without_persistence() {
        let _serial = crate::vault::TEST_LOCK.lock().unwrap();
        let temp = tempfile::tempdir().unwrap();
        let d = dialogs();
        let root = temp.path().join("vaults");
        let mut c = Controller::new(root.clone());
        let view = run(&mut c, Action::Demo {}, &d);
        assert!(!root.exists());
        assert!(!serde_json::to_string(&view).unwrap().contains("La cita"));
        let preview = run(&mut c, Action::DemoStep { approve: true }, &d);
        let Screen::Demo { lines, .. } = preview.screen else {
            panic!("Falta consentimiento ficticio")
        };
        assert!(matches!(lines[0], Line::Private { position: 1 }));
        assert!(matches!(lines[1], Line::Revealed { position: 2, .. }));
        assert!(
            matches!(lines[2], Line::Revealed { position: 3, .. }),
            "El 03 ya está autorizado y debe permanecer en el acumulado"
        );
        let view = run(&mut c, Action::DemoStep { approve: true }, &d);
        assert!(
            serde_json::to_string(&view)
                .unwrap()
                .contains("Voy a denunciar")
        );
        assert!(!root.exists());
        unlock(&mut c, DesktopMode::Source, &d);
        c.draft = Some(vec![FrozenLine {
            alias: "A".into(),
            text: "Ficticio".into(),
        }]);
        let id = preview_id(run(
            &mut c,
            Action::PreviewInitial {
                label: "Ejemplo".into(),
                slots: vec![1],
            },
            &d,
        ));
        c.ticket.as_mut().unwrap().created = SystemTime::now() - Duration::from_secs(121);
        assert!(
            c.dispatch(
                Action::Commit {
                    preview_id: id,
                    confirm_all: true,
                    codes: false
                },
                &d
            )
            .error
            .is_some()
        );
        assert!(c.vault.as_ref().unwrap().list_cases(0).unwrap().is_empty());
    }
    #[test]
    fn demo_denial_discrepancies_recipient_and_restart_are_ephemeral() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("sin-almacen");
        let d = dialogs();
        let mut c = Controller::new(root.clone());
        run(&mut c, Action::Demo {}, &d);
        let id = c.demo.as_ref().unwrap().viewer.receipt_id().to_owned();
        run(&mut c, Action::DemoStep { approve: true }, &d);
        let denied = run(&mut c, Action::DemoStep { approve: false }, &d);
        assert!(denied.message.contains("no se ha creado ninguna respuesta"));
        assert_eq!(c.demo.as_ref().unwrap().files.len(), 1);
        assert!(
            !serde_json::to_string(&denied)
                .unwrap()
                .contains("Voy a denunciar")
        );
        run(&mut c, Action::DemoStep { approve: true }, &d);
        run(&mut c, Action::DemoStep { approve: true }, &d);
        let before = c.demo.as_ref().unwrap().viewer.snapshot().unwrap();
        for different_receipt in [false, true] {
            let v = run(&mut c, Action::DemoCheck { different_receipt }, &d);
            assert!(v.message.contains("verificador rechazó"));
            assert_eq!(id, c.demo.as_ref().unwrap().viewer.receipt_id());
            assert_eq!(
                *before,
                *c.demo.as_ref().unwrap().viewer.snapshot().unwrap()
            );
            let json = serde_json::to_string(&v).unwrap();
            assert!(json.contains("Voy a denunciar") && json.contains("Si haces eso"));
            assert!(!json.contains("La cita"));
        }
        let v = run(&mut c, Action::DemoRecipient {}, &d);
        let Screen::Demo {
            files: Some(files), ..
        } = v.screen
        else {
            panic!("Archivos autorizados")
        };
        assert_eq!(files.len(), 3);
        for file in files {
            read_document(Document::Envelope, file.as_bytes()).unwrap();
        }
        run(&mut c, Action::Demo {}, &d);
        assert_ne!(id, c.demo.as_ref().unwrap().viewer.receipt_id());
        run(&mut c, Action::Home {}, &d);
        assert!(c.demo.is_none() && !root.exists());
        assert!(Controller::new(root.clone()).demo.is_none());
        assert!(!root.exists());
    }
    #[test]
    fn exposure_counts_cumulative_positions_without_anonymity_score() {
        for (total, shared, expected) in [
            (256, 3, "98,83"),
            (3, 1, "66,67"),
            (1, 1, "0,00"),
            (1, 0, "100,00"),
            (0, 0, "0,00"),
        ] {
            let lines: Vec<Line> = (1..=total)
                .map(|p| {
                    if p <= shared {
                        Line::Revealed {
                            position: p,
                            alias: "A".into(),
                            text: "Ficticio".into(),
                        }
                    } else {
                        Line::Private { position: p }
                    }
                })
                .collect();
            let report = Exposure::from_lines(&lines);
            assert_eq!(report.total, total as usize);
            assert_eq!(report.shared, shared as usize);
            assert_eq!(report.private, (total - shared) as usize);
            assert_eq!(report.private_percent, expected);
        }
    }

    // --- Diagnóstico -------------------------------------------------------
    use sealedlines_diagnostics::testing::{capture, capture_lines, named};
    use sealedlines_diagnostics::{Config, Format};
    use serde_json::Value;
    use std::collections::BTreeSet;
    use tracing::level_filters::LevelFilter;

    /// Etiqueta serde y JSON mínimo de cada variante.
    const ACTIONS: [(&str, &str); 38] = [
        ("status", r#"{"type":"status"}"#),
        ("interact", r#"{"type":"interact"}"#),
        ("home", r#"{"type":"home"}"#),
        ("lock", r#"{"type":"lock"}"#),
        ("select_mode", r#"{"type":"select_mode","mode":"source"}"#),
        (
            "unlock",
            r#"{"type":"unlock","phrase":"x","confirmation":null}"#,
        ),
        ("list", r#"{"type":"list","page":0}"#),
        ("open_case", r#"{"type":"open_case","id":"x"}"#),
        ("import", r#"{"type":"import"}"#),
        (
            "review_page",
            r#"{"type":"review_page","page":0,"query":""}"#,
        ),
        ("mark_barrier", r#"{"type":"mark_barrier","record":1}"#),
        (
            "set_date_order",
            r#"{"type":"set_date_order","day_first":true}"#,
        ),
        (
            "prepare_range",
            r#"{"type":"prepare_range","start":1,"end":2}"#,
        ),
        (
            "accept_range",
            r#"{"type":"accept_range","boundaries":true,"participants":true,"warnings":true}"#,
        ),
        (
            "preview_initial",
            r#"{"type":"preview_initial","label":"x","slots":[1]}"#,
        ),
        (
            "commit",
            r#"{"type":"commit","preview_id":"x","confirm_all":false}"#,
        ),
        ("choose_exchange", r#"{"type":"choose_exchange"}"#),
        ("codes_done", r#"{"type":"codes_done"}"#),
        ("scan_start", r#"{"type":"scan_start"}"#),
        (
            "scan_frame",
            r#"{"type":"scan_frame","width":64,"height":64,"luma":""}"#,
        ),
        ("scan_cancel", r#"{"type":"scan_cancel"}"#),
        (
            "accept_delivery",
            r#"{"type":"accept_delivery","preview_id":"x"}"#,
        ),
        (
            "decide",
            r#"{"type":"decide","preview_id":"x","approve":true,"confirm_all":false}"#,
        ),
        ("request", r#"{"type":"request","position":1}"#),
        ("compare", r#"{"type":"compare","id":"x"}"#),
        (
            "cancel_request",
            r#"{"type":"cancel_request","position":1}"#,
        ),
        (
            "reactivate_request",
            r#"{"type":"reactivate_request","position":1}"#,
        ),
        ("retry", r#"{"type":"retry","operation":"x"}"#),
        ("delete", r#"{"type":"delete","confirmed":true}"#),
        ("share_again", r#"{"type":"share_again"}"#),
        ("discard", r#"{"type":"discard"}"#),
        ("demo", r#"{"type":"demo"}"#),
        ("demo_step", r#"{"type":"demo_step","approve":true}"#),
        (
            "demo_check",
            r#"{"type":"demo_check","different_receipt":false}"#,
        ),
        ("demo_recipient", r#"{"type":"demo_recipient"}"#),
        (
            "panic",
            r#"{"type":"panic","scope":"all","confirmed":true}"#,
        ),
        (
            "set_duress",
            r#"{"type":"set_duress","current":"x","phrase":"y","confirmation":"y"}"#,
        ),
        ("clear_duress", r#"{"type":"clear_duress"}"#),
    ];
    /// Posición de la variante en `ACTIONS`. Al añadir una acción, este `match`
    /// deja de compilar hasta que se incorpora a la lista y a la prueba.
    fn action_index(action: &Action) -> usize {
        match action {
            Action::Status {} => 0,
            Action::Interact {} => 1,
            Action::Home {} => 2,
            Action::Lock {} => 3,
            Action::SelectMode { .. } => 4,
            Action::Unlock { .. } => 5,
            Action::List { .. } => 6,
            Action::OpenCase { .. } => 7,
            Action::Import {} => 8,
            Action::ReviewPage { .. } => 9,
            Action::MarkBarrier { .. } => 10,
            Action::SetDateOrder { .. } => 11,
            Action::PrepareRange { .. } => 12,
            Action::AcceptRange { .. } => 13,
            Action::PreviewInitial { .. } => 14,
            Action::Commit { .. } => 15,
            Action::ChooseExchange {} => 16,
            Action::CodesDone {} => 17,
            Action::ScanStart {} => 18,
            Action::ScanFrame { .. } => 19,
            Action::ScanCancel {} => 20,
            Action::AcceptDelivery { .. } => 21,
            Action::Decide { .. } => 22,
            Action::Request { .. } => 23,
            Action::Compare { .. } => 24,
            Action::CancelRequest { .. } => 25,
            Action::ReactivateRequest { .. } => 26,
            Action::Retry { .. } => 27,
            Action::Delete { .. } => 28,
            Action::ShareAgain {} => 29,
            Action::Discard {} => 30,
            Action::Demo {} => 31,
            Action::DemoStep { .. } => 32,
            Action::DemoCheck { .. } => 33,
            Action::DemoRecipient {} => 34,
            Action::Panic { .. } => 35,
            Action::SetDuress { .. } => 36,
            Action::ClearDuress {} => 37,
        }
    }
    #[test]
    fn diag_action_name_matches_serde_tag_for_every_variant() {
        let mut names = BTreeSet::new();
        for (index, (tag, json)) in ACTIONS.iter().enumerate() {
            let action: Action = serde_json::from_str(json).unwrap();
            assert_eq!(action.name(), *tag);
            assert_eq!(action_index(&action), index, "{tag}");
            assert!(names.insert(action.name()));
        }
        assert_eq!(names.len(), ACTIONS.len());
    }

    /// Ejecuta acciones de una en una, comprueba el contrato de cada operación
    /// y acumula todos los eventos y los identificadores que salen en las vistas.
    #[derive(Default)]
    struct Recorder {
        events: Vec<Value>,
        correlations: Vec<String>,
        operations: BTreeSet<String>,
        ids: Vec<String>,
    }
    impl Recorder {
        fn act(&mut self, c: &mut Controller, action: Action, d: &Dialog) -> View {
            let name = action.name();
            let (view, events) = capture(|| c.dispatch(action, d));
            let completed = named(&events, "operation.completed");
            assert_eq!(completed.len(), 1, "{name}: un único cierre por acción");
            let done = completed[0];
            assert_eq!(done["operation"], name);
            let correlation = done["correlation_id"].as_str().unwrap().to_owned();
            assert_eq!(correlation.len(), 32, "{name}");
            assert!(correlation.bytes().all(|b| b.is_ascii_hexdigit()), "{name}");
            assert!(done["duration_ms"].is_u64(), "{name}");
            assert_eq!(
                done["outcome"],
                if view.error.is_some() { "error" } else { "ok" },
                "{name}"
            );
            assert_eq!(
                done["error_code"].is_string(),
                view.error.is_some(),
                "{name}"
            );
            for event in &events {
                assert_eq!(event["operation"], name, "{event}");
                assert_eq!(event["correlation_id"], correlation.as_str(), "{event}");
            }
            assert!(
                !self.correlations.contains(&correlation),
                "{name}: identificador repetido"
            );
            self.correlations.push(correlation);
            self.operations.insert(name.into());
            self.events.extend(events);
            self.collect_ids(&view);
            view
        }
        fn ok(&mut self, c: &mut Controller, action: Action, d: &Dialog) -> View {
            let view = self.act(c, action, d);
            assert!(
                view.error.is_none(),
                "{}",
                view.error.as_deref().unwrap_or("")
            );
            view
        }
        fn collect_ids(&mut self, view: &View) {
            match &view.screen {
                Screen::Cases { cases, .. } => self.ids.extend(cases.iter().map(|c| c.id.clone())),
                Screen::Case { case } => {
                    self.ids.push(case.receipt_id.clone());
                    self.ids
                        .extend(case.operations.iter().map(|(id, _)| id.clone()));
                }
                Screen::Preview { preview } => {
                    self.ids.push(preview.id.clone());
                    self.ids.push(preview.receipt_id.clone());
                }
                Screen::Demo { receipt_id, .. } => self.ids.push(receipt_id.clone()),
                _ => {}
            }
        }
    }
    fn case_of(view: View) -> CaseView {
        let Screen::Case { case } = view.screen else {
            panic!("Vista de expediente")
        };
        case
    }
    fn level<'a>(events: &'a [Value], name: &str) -> Vec<&'a str> {
        named(events, name)
            .iter()
            .map(|e| e["level"].as_str().unwrap())
            .collect()
    }
    /// Fuente con una entrega inicial y lector con una petición sobre el 02.
    /// Devuelve el recibo y deja al lector desbloqueado con el expediente abierto.
    fn exchange_until_request(
        c: &mut Controller,
        d: &Dialog,
        temp: &std::path::Path,
    ) -> (String, PathBuf) {
        unlock(c, DesktopMode::Source, d);
        c.import = Some(
            ImportSession::parse(include_bytes!("../../../examples/whatsapp/android.txt")).unwrap(),
        );
        run(c, Action::PrepareRange { start: 2, end: 4 }, d);
        run(
            c,
            Action::AcceptRange {
                boundaries: true,
                participants: true,
                warnings: true,
            },
            d,
        );
        let ticket = preview_id(run(
            c,
            Action::PreviewInitial {
                label: "Redacción ficticia".into(),
                slots: vec![3],
            },
            d,
        ));
        let initial = temp.join("initial.slines");
        d.save.borrow_mut().push_back(initial.clone());
        let id = case_of(run(
            c,
            Action::Commit {
                preview_id: ticket,
                confirm_all: false,
                codes: false,
            },
            d,
        ))
        .receipt_id;
        unlock(c, DesktopMode::Viewer, d);
        d.open.borrow_mut().push_back(initial);
        let ticket = preview_id(run(c, Action::ChooseExchange {}, d));
        run(c, Action::AcceptDelivery { preview_id: ticket }, d);
        let request = temp.join("request.slines");
        d.save.borrow_mut().push_back(request.clone());
        run(
            c,
            Action::Request {
                position: 2,
                codes: false,
            },
            d,
        );
        (id, request)
    }

    /// Imagen de cámara sintética con el código de una trama.
    fn frame_action(matrix: &Matrix) -> Action {
        use base64::{Engine, prelude::BASE64_STANDARD};
        let (width, height, luma) = codes::render(matrix, 4, 24);
        Action::ScanFrame {
            width,
            height,
            luma: BASE64_STANDARD.encode(luma),
        }
    }
    fn blank_frame() -> Action {
        use base64::{Engine, prelude::BASE64_STANDARD};
        Action::ScanFrame {
            width: 64,
            height: 64,
            luma: BASE64_STANDARD.encode([200u8; 64 * 64]),
        }
    }
    fn frames_of(view: View, expected: &str) -> Vec<Matrix> {
        let Screen::Codes { kind, frames, .. } = view.screen else {
            panic!("Pantalla de códigos")
        };
        assert_eq!(kind, expected);
        frames
    }
    /// Enseña todas las tramas al lector, de la última a la primera.
    fn scan_all(c: &mut Controller, d: &Dialog, frames: &[Matrix]) -> View {
        run(c, Action::ScanStart {}, d);
        let mut last = None;
        for (seen, matrix) in frames.iter().rev().enumerate() {
            let view = run(c, frame_action(matrix), d);
            if seen + 1 < frames.len() {
                assert!(matches!(view.screen, Screen::Scan { received, total }
                        if received == seen + 1 && total == frames.len()));
            }
            last = Some(view);
        }
        last.unwrap()
    }
    fn slines_in(directory: &std::path::Path) -> usize {
        std::fs::read_dir(directory)
            .unwrap()
            .filter_map(Result::ok)
            .filter(|e| e.path().extension().is_some_and(|e| e == "slines"))
            .count()
    }

    #[test]
    fn qr_full_exchange_by_codes_uses_the_same_checks_and_writes_no_file() {
        let _serial = crate::vault::TEST_LOCK.lock().unwrap();
        let temp = tempfile::tempdir().unwrap();
        let d = dialogs();
        let mut c = Controller::new(temp.path().join("vaults"));

        // Fuente: primera entrega mostrada como códigos, sin diálogo ni archivo.
        unlock(&mut c, DesktopMode::Source, &d);
        c.import = Some(
            ImportSession::parse(include_bytes!("../../../examples/whatsapp/android.txt")).unwrap(),
        );
        run(&mut c, Action::PrepareRange { start: 2, end: 4 }, &d);
        run(
            &mut c,
            Action::AcceptRange {
                boundaries: true,
                participants: true,
                warnings: true,
            },
            &d,
        );
        let ticket = preview_id(run(
            &mut c,
            Action::PreviewInitial {
                label: "Redacción ficticia".into(),
                slots: vec![3],
            },
            &d,
        ));
        let (view, events) = capture(|| {
            run(
                &mut c,
                Action::Commit {
                    preview_id: ticket,
                    confirm_all: false,
                    codes: true,
                },
                &d,
            )
        });
        let json = serde_json::to_string(&view).unwrap();
        assert!(!json.contains("Si haces") && !json.contains("La cita"));
        let initial = frames_of(view, "initial");
        assert!(initial.len() > 1);
        assert_eq!(
            named(&events, "delivery.export_result")[0]["result"],
            "reserved"
        );
        let shown = named(&events, "codes.shown");
        assert_eq!(shown.len(), 1);
        assert_eq!(shown[0]["kind"], "initial");
        assert_eq!(shown[0]["count"], initial.len());
        assert!(named(&events, "delivery.written").is_empty());
        // El sondeo conserva los códigos en pantalla.
        assert_eq!(
            frames_of(run(&mut c, Action::Status {}, &d), "initial"),
            initial
        );
        let case = case_of(run(&mut c, Action::CodesDone {}, &d));
        let id = case.receipt_id.clone();
        // La salida queda guardada y sin marcar como escrita.
        assert_eq!(case.operations, [("initial".to_owned(), false)]);
        let stored = c.vault.as_mut().unwrap().outbox(&id, "initial").unwrap();
        assert_eq!(initial, codes::matrices(&stored).unwrap());

        // Repetir la misma salida por códigos no vuelve a firmar: mismos códigos.
        let ticket = preview_id(run(
            &mut c,
            Action::Retry {
                operation: "initial".into(),
            },
            &d,
        ));
        let again = run(
            &mut c,
            Action::Commit {
                preview_id: ticket,
                confirm_all: false,
                codes: true,
            },
            &d,
        );
        assert_eq!(frames_of(again, "initial"), initial);

        // Lector: la cámara lee la entrega y llega al mismo resumen sin contenido.
        unlock(&mut c, DesktopMode::Viewer, &d);
        let (view, events) = capture(|| scan_all(&mut c, &d, &initial));
        assert!(c.scan.is_none());
        let json = serde_json::to_string(&view).unwrap();
        assert!(!json.contains("Si haces"));
        assert_eq!(named(&events, "codes.scan_started").len(), 1);
        let received = named(&events, "codes.received");
        assert_eq!(received.len(), 1);
        assert_eq!(received[0]["bytes"], stored.len());
        assert_eq!(named(&events, "exchange.opened")[0]["kind"], "initial");
        let Screen::Preview { preview } = &view.screen else {
            panic!("Resumen verificado")
        };
        assert_eq!(preview.purpose, "delivery");
        assert_eq!(preview.positions, [3]);
        let ticket = preview_id(view);
        let view = run(&mut c, Action::AcceptDelivery { preview_id: ticket }, &d);
        let json = serde_json::to_string(&view).unwrap();
        assert!(json.contains("Si haces") && !json.contains("La cita"));

        // Petición del 02 como un único código.
        let request = frames_of(
            run(
                &mut c,
                Action::Request {
                    position: 2,
                    codes: true,
                },
                &d,
            ),
            "request",
        );
        assert_eq!(request.len(), 1);

        // Fuente: lee la petición, la revisa y responde con códigos.
        unlock(&mut c, DesktopMode::Source, &d);
        let view = scan_all(&mut c, &d, &request);
        let Screen::Preview { preview } = &view.screen else {
            panic!("Revisión de la petición")
        };
        assert_eq!(preview.purpose, "grant");
        assert_eq!(preview.positions, [2]);
        let grant = frames_of(
            run(
                &mut c,
                Action::Decide {
                    preview_id: preview_id(view),
                    approve: true,
                    confirm_all: false,
                    codes: true,
                },
                &d,
            ),
            "grant",
        );
        let grant_bytes = {
            let vault = c.vault.as_mut().unwrap();
            let operation = vault
                .operations(&id)
                .unwrap()
                .into_iter()
                .map(|(operation, _)| operation)
                .find(|operation| operation != "initial")
                .unwrap();
            vault.outbox(&id, &operation).unwrap()
        };

        // Lector: una copia alterada llega completa por la cámara y se rechaza
        // en la verificación de siempre, sin tocar el expediente.
        unlock(&mut c, DesktopMode::Viewer, &d);
        run(&mut c, Action::OpenCase { id: id.clone() }, &d);
        let mut tampered = grant_bytes.clone();
        let middle = tampered.len() / 2;
        tampered[middle] = if tampered[middle] == b'A' { b'B' } else { b'A' };
        let forged = codes::matrices(&tampered).unwrap();
        run(&mut c, Action::ScanStart {}, &d);
        let mut rejected = None;
        for matrix in &forged {
            rejected = Some(c.dispatch(frame_action(matrix), &d));
        }
        let rejected = rejected.unwrap();
        assert!(rejected.error.is_some());
        assert!(c.scan.is_none());
        let json = serde_json::to_string(&rejected).unwrap();
        assert!(matches!(rejected.screen, Screen::Case { .. }));
        assert!(!json.contains("Voy a denunciar"));

        // Lectura real con ruido: imagen sin códigos, un código ajeno, tramas
        // de otro envío y repeticiones. El progreso se conserva.
        run(&mut c, Action::ScanStart {}, &d);
        run(&mut c, blank_frame(), &d);
        run(&mut c, frame_action(&grant[0]), &d);
        let ((foreign, repeated), events) = capture(|| {
            (
                c.dispatch(frame_action(&initial[0]), &d),
                c.dispatch(frame_action(&initial[1]), &d),
            )
        });
        assert_eq!(
            foreign.error.as_deref(),
            Some(CodeError::Foreign.to_string().as_str())
        );
        assert!(repeated.error.is_some());
        // El mismo motivo se anota una sola vez.
        let warned = named(&events, "codes.frame_rejected");
        assert_eq!(warned.len(), 1);
        assert_eq!(warned[0]["error_code"], "QR_FOREIGN");
        assert!(
            matches!(foreign.screen, Screen::Scan { received: 1, total } if total == grant.len())
        );
        run(&mut c, frame_action(&grant[0]), &d);
        let mut view = None;
        for matrix in &grant[1..] {
            view = Some(run(&mut c, frame_action(matrix), &d));
        }
        let view = run(
            &mut c,
            Action::AcceptDelivery {
                preview_id: preview_id(view.unwrap()),
            },
            &d,
        );
        let json = serde_json::to_string(&view).unwrap();
        assert!(json.contains("Voy a denunciar") && !json.contains("La cita"));

        // Ningún diálogo se ha usado y no existe ningún archivo de intercambio.
        assert_eq!(slines_in(temp.path()), 0);
        assert!(d.save.borrow().is_empty() && d.open.borrow().is_empty());
    }

    #[test]
    fn qr_reader_closes_on_lock_cancel_and_any_other_action() {
        let _serial = crate::vault::TEST_LOCK.lock().unwrap();
        let temp = tempfile::tempdir().unwrap();
        let d = dialogs();
        let mut c = Controller::new(temp.path().join("vaults"));
        // Bloqueado no hay lector.
        assert!(c.dispatch(Action::ScanStart {}, &d).error.is_some());
        assert!(c.scan.is_none());
        unlock(&mut c, DesktopMode::Viewer, &d);
        let view = run(&mut c, Action::ScanStart {}, &d);
        assert!(matches!(
            view.screen,
            Screen::Scan {
                received: 0,
                total: 0
            }
        ));
        // Cancelar vuelve a la lista y suelta el lector.
        let view = run(&mut c, Action::ScanCancel {}, &d);
        assert!(matches!(view.screen, Screen::Cases { .. }));
        assert!(c.scan.is_none());
        // Una imagen tardía no reabre nada ni cambia de pantalla.
        let late = c.dispatch(blank_frame(), &d);
        assert!(late.error.is_some());
        assert!(matches!(late.screen, Screen::Cases { .. }));
        // Otra acción cierra el lector.
        run(&mut c, Action::ScanStart {}, &d);
        run(&mut c, Action::List { page: 0 }, &d);
        assert!(c.scan.is_none());
        // También cuando la acción no cambia de pantalla por sí misma: un
        // diálogo de archivo cancelado no deja el lector a medias.
        run(&mut c, Action::ScanStart {}, &d);
        let view = run(&mut c, Action::ChooseExchange {}, &d);
        assert!(matches!(view.screen, Screen::Cases { .. }));
        assert!(c.scan.is_none());
        // Bloquear lo cierra y las imágenes dejan de admitirse.
        run(&mut c, Action::ScanStart {}, &d);
        run(&mut c, Action::Lock {}, &d);
        assert!(c.scan.is_none());
        let locked = c.dispatch(blank_frame(), &d);
        assert_eq!(locked.error.as_deref(), Some("Desbloquea el almacén"));
        assert!(matches!(locked.screen, Screen::Unlock { .. }));
        // Las imágenes de la cámara no aplazan el bloqueo por inactividad.
        unlock(&mut c, DesktopMode::Viewer, &d);
        run(&mut c, Action::ScanStart {}, &d);
        c.last_activity = SystemTime::now() - Duration::from_secs(299);
        run(&mut c, blank_frame(), &d);
        c.last_activity = SystemTime::now() - Duration::from_secs(301);
        assert!(c.dispatch(blank_frame(), &d).locked);
        assert!(c.scan.is_none());
        // Imágenes con forma inválida: código estable y lector intacto.
        unlock(&mut c, DesktopMode::Viewer, &d);
        run(&mut c, Action::ScanStart {}, &d);
        for (width, height, luma) in [
            (64, 64, "no es base64".to_owned()),
            (64, 65, "AAAA".to_owned()),
            (0, 0, String::new()),
            (64, 64, "A".repeat(2_000_000)),
        ] {
            let view = c.dispatch(
                Action::ScanFrame {
                    width,
                    height,
                    luma,
                },
                &d,
            );
            assert_eq!(
                view.error.as_deref(),
                Some(CodeError::Image.to_string().as_str())
            );
            assert!(matches!(view.screen, Screen::Scan { .. }));
        }
        assert!(c.scan.is_some());
    }

    #[test]
    fn qr_output_too_large_for_codes_is_refused_before_reserving() {
        let _serial = crate::vault::TEST_LOCK.lock().unwrap();
        let temp = tempfile::tempdir().unwrap();
        let d = dialogs();
        let mut c = Controller::new(temp.path().join("vaults"));
        unlock(&mut c, DesktopMode::Source, &d);
        c.draft = Some(
            (0..8)
                .map(|n| FrozenLine {
                    alias: "A".into(),
                    text: format!("Texto ficticio {n} ").repeat(400),
                })
                .collect(),
        );
        let ticket = preview_id(run(
            &mut c,
            Action::PreviewInitial {
                label: "Ejemplo".into(),
                slots: (1..=8).collect(),
            },
            &d,
        ));
        let (view, events) = capture(|| {
            c.dispatch(
                Action::Commit {
                    preview_id: ticket,
                    confirm_all: true,
                    codes: true,
                },
                &d,
            )
        });
        assert_eq!(
            view.error.as_deref(),
            Some(CodeError::TooLarge.to_string().as_str())
        );
        let refused = named(&events, "codes.rejected");
        assert_eq!(refused.len(), 1);
        assert_eq!(refused[0]["error_code"], "QR_TOO_LARGE");
        assert_eq!(refused[0]["limit"], codes::MAX_TRANSFER);
        // Nada se ha reservado ni guardado: sigue sin expedientes.
        assert!(c.vault.as_ref().unwrap().list_cases(0).unwrap().is_empty());
        assert!(named(&events, "outbox.reserve").is_empty());
    }

    #[test]
    fn diag_full_flow_one_operation_per_action_and_no_private_data() {
        const PHRASE: &str = "FRASE_CENTINELA_secreta_0001";
        const LABEL: &str = "ETIQUETA_CENTINELA_destinatario";
        const QUERY: &str = "CONSULTA_CENTINELA";
        const ROOT: &str = "RAIZ_CENTINELA_almacenes";
        const CHAT: &str = "CHAT_CENTINELA.txt";
        const OTHER_RECEIPT: &str = "RECIBO_CENTINELA_ajeno";
        let _serial = crate::vault::TEST_LOCK.lock().unwrap();
        let temp = tempfile::tempdir().unwrap();
        let d = dialogs();
        let mut c = Controller::new(temp.path().join(ROOT));
        let mut r = Recorder::default();
        let chat = temp.path().join(CHAT);
        std::fs::write(
            &chat,
            "21/12/26, 9:14 - Aviso del sistema\n\
             21/12/26, 9:15 - ALIAS_CENTINELA_UNO: TEXTO_CENTINELA_PRIMERO del martes.\n\
             21/12/26, 9:16 - ALIAS_CENTINELA_UNO: TEXTO_CENTINELA_SEGUNDO del vertido.\n\
             21/12/26, 9:16 - ALIAS_CENTINELA_DOS: TEXTO_CENTINELA_TERCERO de mañana.\n",
        )
        .unwrap();
        let unlock_with = |r: &mut Recorder, c: &mut Controller, mode| {
            r.ok(c, Action::SelectMode { mode }, &d);
            r.ok(
                c,
                Action::Unlock {
                    phrase: PHRASE.into(),
                    confirmation: Some(PHRASE.into()),
                },
                &d,
            );
        };

        // Sondeo y fallos con el almacén bloqueado.
        r.ok(&mut c, Action::Status {}, &d);
        assert_eq!(
            r.act(&mut c, Action::Interact {}, &d).error.as_deref(),
            Some("Desbloquea el almacén")
        );

        // Fuente: importación, revisión, entrega inicial y reintento.
        unlock_with(&mut r, &mut c, DesktopMode::Source);
        r.ok(&mut c, Action::Interact {}, &d);
        r.ok(&mut c, Action::List { page: 0 }, &d);
        r.ok(&mut c, Action::Import {}, &d); // diálogo cancelado
        d.open.borrow_mut().push_back(chat);
        let v = r.ok(&mut c, Action::Import {}, &d);
        assert!(
            serde_json::to_string(&v)
                .unwrap()
                .contains("TEXTO_CENTINELA_PRIMERO")
        );
        r.ok(
            &mut c,
            Action::ReviewPage {
                page: 0,
                query: QUERY.into(),
            },
            &d,
        );
        // El archivo ya demuestra el orden de fecha: no se puede imponer otro.
        assert_eq!(
            r.act(&mut c, Action::SetDateOrder { day_first: false }, &d)
                .error
                .as_deref(),
            Some(ImportError::DateOrder.message())
        );
        r.ok(&mut c, Action::PrepareRange { start: 2, end: 4 }, &d);
        r.ok(
            &mut c,
            Action::AcceptRange {
                boundaries: true,
                participants: true,
                warnings: true,
            },
            &d,
        );
        assert_eq!(
            r.act(&mut c, Action::MarkBarrier { record: 1 }, &d)
                .error
                .as_deref(),
            Some("Importa una conversación")
        );
        let ticket = preview_id(r.ok(
            &mut c,
            Action::PreviewInitial {
                label: LABEL.into(),
                slots: vec![3],
            },
            &d,
        ));
        let initial = temp.path().join("initial.slines");
        d.save.borrow_mut().push_back(initial.clone());
        let case = case_of(r.ok(
            &mut c,
            Action::Commit {
                preview_id: ticket.clone(),
                confirm_all: false,
                codes: false,
            },
            &d,
        ));
        let id = case.receipt_id.clone();
        assert!(
            r.act(
                &mut c,
                Action::Commit {
                    preview_id: ticket,
                    confirm_all: false,
                    codes: false
                },
                &d
            )
            .error
            .is_some()
        );
        let ticket = preview_id(r.ok(
            &mut c,
            Action::Retry {
                operation: case.operations[0].0.clone(),
            },
            &d,
        ));
        r.ok(
            &mut c,
            Action::Commit {
                preview_id: ticket,
                confirm_all: false,
                codes: false,
            },
            &d,
        ); // exportación cancelada
        r.ok(&mut c, Action::OpenCase { id: id.clone() }, &d);
        r.ok(&mut c, Action::ShareAgain {}, &d);
        r.ok(&mut c, Action::Discard {}, &d);

        // Lector: entrega inicial, petición y cotejo.
        unlock_with(&mut r, &mut c, DesktopMode::Viewer);
        d.open.borrow_mut().push_back(initial);
        let ticket = preview_id(r.ok(&mut c, Action::ChooseExchange {}, &d));
        r.ok(&mut c, Action::AcceptDelivery { preview_id: ticket }, &d);
        let request = temp.path().join("request.slines");
        d.save.borrow_mut().push_back(request.clone());
        r.ok(
            &mut c,
            Action::Request {
                position: 2,
                codes: false,
            },
            &d,
        );
        r.ok(&mut c, Action::CancelRequest { position: 2 }, &d);
        r.ok(&mut c, Action::ReactivateRequest { position: 2 }, &d);
        assert!(
            r.act(
                &mut c,
                Action::Compare {
                    id: OTHER_RECEIPT.into()
                },
                &d
            )
            .error
            .is_some()
        );
        r.ok(&mut c, Action::Compare { id: id.clone() }, &d);

        // Fuente: decisión sobre la petición.
        unlock_with(&mut r, &mut c, DesktopMode::Source);
        d.open.borrow_mut().push_back(request);
        let ticket = preview_id(r.ok(&mut c, Action::ChooseExchange {}, &d));
        let grant = temp.path().join("grant.slines");
        d.save.borrow_mut().push_back(grant.clone());
        r.ok(
            &mut c,
            Action::Decide {
                preview_id: ticket,
                approve: true,
                confirm_all: false,
                codes: false,
            },
            &d,
        );

        // Lector: ampliación, borrado y bloqueo.
        unlock_with(&mut r, &mut c, DesktopMode::Viewer);
        r.ok(&mut c, Action::OpenCase { id: id.clone() }, &d);
        d.open.borrow_mut().push_back(grant);
        let ticket = preview_id(r.ok(&mut c, Action::ChooseExchange {}, &d));
        let v = r.ok(&mut c, Action::AcceptDelivery { preview_id: ticket }, &d);
        assert!(
            serde_json::to_string(&v)
                .unwrap()
                .contains("TEXTO_CENTINELA_SEGUNDO")
        );
        // Lector de códigos: se abre, recibe una imagen sin códigos y se cierra.
        r.ok(&mut c, Action::ScanStart {}, &d);
        r.ok(&mut c, blank_frame(), &d);
        r.ok(&mut c, Action::ScanCancel {}, &d);
        assert_eq!(
            r.act(&mut c, Action::CodesDone {}, &d).error.as_deref(),
            Some("No hay códigos en pantalla")
        );
        r.ok(&mut c, Action::Delete { confirmed: true }, &d);
        r.ok(&mut c, Action::Lock {}, &d);

        // Ejemplo ficticio.
        r.ok(&mut c, Action::Demo {}, &d);
        r.ok(&mut c, Action::DemoStep { approve: true }, &d);
        r.ok(&mut c, Action::DemoStep { approve: true }, &d);
        r.ok(
            &mut c,
            Action::DemoCheck {
                different_receipt: false,
            },
            &d,
        );
        r.ok(&mut c, Action::DemoRecipient {}, &d);
        r.ok(&mut c, Action::Home {}, &d);

        // Borrado de pánico de todo lo anterior.
        r.ok(
            &mut c,
            Action::Panic {
                scope: WipeScope::All,
                confirmed: true,
            },
            &d,
        );

        // (a) Todas las acciones han pasado por el contrato de operación, salvo
        // las dos de la frase de coacción, que no dejan constancia a propósito.
        let expected: BTreeSet<String> = ACTIONS
            .iter()
            .map(|(tag, json)| (serde_json::from_str::<Action>(json).unwrap(), *tag))
            .filter(|(action, _)| !action.is_unlogged())
            .map(|(_, tag)| tag.to_owned())
            .collect();
        assert_eq!(expected.len(), ACTIONS.len() - 2);
        assert_eq!(r.operations, expected);

        // Transiciones del controlador presentes en el flujo.
        for name in [
            "session.select_mode",
            "session.guard_denied",
            "vault.unlock_requested",
            "vault.lock",
            "import.started",
            "import.review_page",
            "import.range_accepted",
            "consent.ticket_issued",
            "consent.ticket_rejected",
            "consent.decided",
            "exchange.opened",
            "delivery.accepted",
            "delivery.export_result",
            "request.created",
            "request.cancelled",
            "request.reactivated",
            "receipt.compared",
            "case.deleted",
            "codes.scan_started",
            "codes.scan_cancelled",
            "demo.started",
            "demo.step",
            "demo.check",
            "demo.recipient",
        ] {
            assert!(!named(&r.events, name).is_empty(), "falta {name}");
        }
        let results = |name: &str, field: &str| -> Vec<String> {
            named(&r.events, name)
                .iter()
                .map(|e| e[field].to_string())
                .collect()
        };
        assert_eq!(
            results("import.started", "result"),
            ["\"cancelled\"", "\"selected\""]
        );
        assert_eq!(results("import.range_accepted", "rows"), ["3"]);
        assert_eq!(
            results("exchange.opened", "kind"),
            ["\"initial\"", "\"request\"", "\"grant\""]
        );
        assert_eq!(
            results("delivery.export_result", "result"),
            ["\"written\"", "\"cancelled\"", "\"written\"", "\"written\""]
        );
        assert_eq!(
            results("delivery.accepted", "result"),
            ["\"applied\"", "\"applied\""]
        );
        assert_eq!(results("delivery.accepted", "count"), ["1", "1"]);
        assert_eq!(results("case.deleted", "confirmed"), ["true"]);
        assert!(named(&r.events, "demo.verifier_accepted_tampered").is_empty());

        // (f) Nada privado en ningún evento, propio o de las capas inferiores.
        let all: String = r.events.iter().map(|e| format!("{e}\n")).collect();
        let root = temp.path().to_string_lossy().into_owned();
        let mut forbidden: Vec<String> = [
            PHRASE,
            LABEL,
            QUERY,
            ROOT,
            CHAT,
            OTHER_RECEIPT,
            "CENTINELA",
            "Aviso del sistema",
            "del martes",
            "del vertido",
            "de mañana",
            "Si haces eso",
            "Voy a denunciar",
            "Ejemplo ficticio",
            "initial.slines",
            "request.slines",
            "grant.slines",
            "source.db",
            "viewer.db",
        ]
        .map(String::from)
        .to_vec();
        forbidden.push(root.clone());
        forbidden.extend(
            temp.path()
                .components()
                .filter_map(|part| part.as_os_str().to_str())
                .filter(|part| part.len() >= 6)
                .map(String::from),
        );
        r.ids.sort();
        r.ids.dedup();
        assert!(
            r.ids.len() >= 8,
            "identificadores recogidos: {}",
            r.ids.len()
        );
        // La salida de la entrega inicial se llama siempre "initial": es una
        // palabra fija del formato, no un identificador.
        r.ids.retain(|id| id != "initial");
        assert!(r.ids.iter().all(|id| id.len() >= 16));
        forbidden.extend(r.ids.iter().cloned());
        for secret in &forbidden {
            assert!(!all.contains(secret.as_str()), "fuga en el diagnóstico");
        }
        assert!(!all.contains("[redacted]"), "campo o valor no admitido");
        for event in &r.events {
            assert!(event["event_name"].is_string(), "{event}");
            assert!(event["message"].is_string(), "{event}");
        }
    }

    #[test]
    fn diag_failures_record_error_code_and_keep_user_text() {
        let _serial = crate::vault::TEST_LOCK.lock().unwrap();
        let temp = tempfile::tempdir().unwrap();
        let d = dialogs();
        let mut c = Controller::new(temp.path().join("vaults"));
        let check = |c: &mut Controller, action: Action, code: &str, text: &str| {
            let name = action.name();
            let (view, events) = capture(|| c.dispatch(action, &d));
            assert_eq!(view.error.as_deref(), Some(text), "{name}");
            let done = named(&events, "operation.completed");
            assert_eq!(done.len(), 1, "{name}");
            assert_eq!(done[0]["operation"], name);
            assert_eq!(done[0]["outcome"], "error", "{name}");
            assert_eq!(done[0]["error_code"], code, "{name}");
            assert_eq!(done[0]["level"], "WARN", "{name}");
            assert!(!serde_json::to_string(&events).unwrap().contains(text));
            events
        };
        let events = check(
            &mut c,
            Action::List { page: 0 },
            "UI_LOCKED",
            "Desbloquea el almacén",
        );
        let denied = named(&events, "session.guard_denied");
        assert_eq!(denied.len(), 1);
        assert_eq!(denied[0]["reason"], "locked");
        assert_eq!(denied[0]["level"], "DEBUG");
        check(
            &mut c,
            Action::Unlock {
                phrase: "frase sintética de pruebas desktop".into(),
                confirmation: None,
            },
            "UI_MODE",
            "Elige un modo",
        );
        run(
            &mut c,
            Action::SelectMode {
                mode: DesktopMode::Viewer,
            },
            &d,
        );
        check(
            &mut c,
            Action::Unlock {
                phrase: "frase sintética de pruebas desktop".into(),
                confirmation: None,
            },
            "UI_CONFIRMATION",
            "Repite la frase para crear el almacén",
        );
        check(
            &mut c,
            Action::Unlock {
                phrase: "corta".into(),
                confirmation: Some("corta".into()),
            },
            "VAULT_PHRASE",
            "Revisa la frase y su confirmación (15 caracteres a 512 bytes)",
        );
        unlock(&mut c, DesktopMode::Viewer, &d);
        let events = check(
            &mut c,
            Action::Import {},
            "UI_MODE",
            "Esta operación pertenece al otro modo",
        );
        assert_eq!(
            named(&events, "session.guard_denied")[0]["reason"],
            "wrong_mode"
        );
        check(
            &mut c,
            Action::Compare { id: "x".into() },
            "UI_STATE",
            "Abre un expediente",
        );
        check(
            &mut c,
            Action::Delete { confirmed: true },
            "UI_STATE",
            "Abre un expediente",
        );
        check(
            &mut c,
            Action::DemoStep { approve: true },
            "UI_STATE",
            "Abre el ejemplo ficticio",
        );
        unlock(&mut c, DesktopMode::Source, &d);
        check(
            &mut c,
            Action::AcceptRange {
                boundaries: true,
                participants: false,
                warnings: true,
            },
            "UI_CONFIRMATION",
            "Confirma los límites, participantes y advertencias",
        );
        check(
            &mut c,
            Action::ReviewPage {
                page: usize::MAX,
                query: String::new(),
            },
            "UI_STATE",
            "Importa una conversación",
        );
        // Un TXT ilegible conserva el código tipado de la capa de importación.
        let broken = temp.path().join("roto.txt");
        std::fs::write(&broken, [0xff, 0xfe, 0x00]).unwrap();
        d.open.borrow_mut().push_back(broken);
        let (view, events) = capture(|| c.dispatch(Action::Import {}, &d));
        let code = named(&events, "operation.completed")[0]["error_code"]
            .as_str()
            .unwrap()
            .to_owned();
        assert!(code.starts_with("IMP_") || code == "APP_INPUT", "{code}");
        assert!(view.error.is_some());
    }

    #[test]
    fn diag_polling_is_silent_at_info_level() {
        let _serial = crate::vault::TEST_LOCK.lock().unwrap();
        let temp = tempfile::tempdir().unwrap();
        let d = dialogs();
        let mut c = Controller::new(temp.path().join("vaults"));
        let config = Config {
            level: LevelFilter::INFO,
            format: Format::Json,
            burst: u32::MAX,
            ..Config::default()
        };
        let poll = |c: &mut Controller| {
            capture_lines(&config, || {
                for _ in 0..50 {
                    assert!(c.dispatch(Action::Status {}, &d).error.is_none());
                    c.view();
                    c.dispatch(Action::Interact {}, &d);
                }
                // El adaptador bloquea de forma redundante desde varios hilos.
                if c.vault.is_none() {
                    c.lock();
                    c.lock();
                }
            })
            .1
        };
        assert_eq!(poll(&mut c), "", "bloqueado");
        unlock(&mut c, DesktopMode::Source, &d);
        assert_eq!(poll(&mut c), "", "desbloqueado");
        // Las imágenes de la cámara llegan varias veces por segundo: tampoco
        // dejan líneas, ni siquiera cuando no contienen un código.
        c.dispatch(Action::ScanStart {}, &d);
        let ((), lines) = capture_lines(&config, || {
            for _ in 0..50 {
                assert!(c.dispatch(blank_frame(), &d).error.is_none());
            }
        });
        assert_eq!(lines, "", "lector");
        c.dispatch(Action::ScanCancel {}, &d);
        // A nivel TRACE el sondeo sí deja su operación, para depurar.
        let (_, events) = capture(|| c.dispatch(Action::Status {}, &d));
        let done = named(&events, "operation.completed");
        assert_eq!(done.len(), 1);
        assert_eq!(done[0]["operation"], "status");
        assert_eq!(done[0]["level"], "TRACE");
        // Una acción real sí aparece a nivel INFO, una sola vez.
        let ((), lines) = capture_lines(&config, || {
            c.dispatch(Action::List { page: 0 }, &d);
        });
        assert_eq!(lines.lines().count(), 1, "{lines}");
        assert!(lines.contains(r#""operation":"list""#) && lines.contains(r#""level":"INFO""#));
    }

    #[test]
    fn diag_auto_lock_and_redundant_lock_events() {
        let _serial = crate::vault::TEST_LOCK.lock().unwrap();
        let temp = tempfile::tempdir().unwrap();
        let d = dialogs();
        let mut c = Controller::new(temp.path().join("vaults"));
        // Inactividad detectada por el hilo de vigilancia (`view`).
        unlock(&mut c, DesktopMode::Source, &d);
        c.last_activity = SystemTime::now() - Duration::from_secs(301);
        let (view, events) = capture(|| {
            let view = c.view();
            c.view();
            c.lock();
            view
        });
        assert!(view.locked);
        let auto = named(&events, "session.auto_lock");
        assert_eq!(auto.len(), 1);
        assert_eq!(auto[0]["reason"], "idle");
        assert_eq!(auto[0]["level"], "INFO");
        let lock = named(&events, "vault.lock");
        assert_eq!(lock.len(), 1, "solo cuando había un almacén abierto");
        assert_eq!(lock[0]["mode"], "source");
        assert_eq!(lock[0]["level"], "DEBUG");
        // El reloj retrocede: se detecta dentro de una acción y es un aviso.
        unlock(&mut c, DesktopMode::Viewer, &d);
        c.last_activity = SystemTime::now() + Duration::from_secs(3600);
        let (view, events) = capture(|| c.dispatch(Action::Status {}, &d));
        assert!(view.locked && view.error.is_none());
        let auto = named(&events, "session.auto_lock");
        assert_eq!(auto.len(), 1);
        assert_eq!(auto[0]["reason"], "clock");
        assert_eq!(auto[0]["level"], "WARN");
        assert_eq!(auto[0]["operation"], "status");
        assert_eq!(named(&events, "vault.lock")[0]["mode"], "viewer");
        // Bloqueo pedido por el usuario: transición sin bloqueo automático.
        unlock(&mut c, DesktopMode::Viewer, &d);
        let (_, events) = capture(|| c.dispatch(Action::Lock {}, &d));
        assert_eq!(named(&events, "vault.lock").len(), 1);
        assert!(named(&events, "session.auto_lock").is_empty());
        let (_, events) = capture(|| c.dispatch(Action::Lock {}, &d));
        assert!(named(&events, "vault.lock").is_empty());
    }

    /// Avisos y errores propios de la acción, sin el cierre de la operación.
    fn high(events: &[Value]) -> Vec<&Value> {
        events
            .iter()
            .filter(|e| e["level"] == "WARN" || e["level"] == "ERROR")
            .filter(|e| e["event_name"] != "operation.completed")
            .collect()
    }
    fn info_names(events: &[Value]) -> Vec<&str> {
        events
            .iter()
            .filter(|e| e["level"] == "INFO" && e["event_name"] != "operation.completed")
            .map(|e| e["event_name"].as_str().unwrap())
            .collect()
    }

    #[test]
    fn diag_cancelled_dialogs_previews_and_duplicates_stay_truthful() {
        let _serial = crate::vault::TEST_LOCK.lock().unwrap();
        let temp = tempfile::tempdir().unwrap();
        let d = dialogs();
        let mut c = Controller::new(temp.path().join("vaults"));
        let (id, request) = exchange_until_request(&mut c, &d, temp.path());

        // Lector: guardar la petición se cancela. No se ha creado nada.
        let (view, events) = capture(|| {
            c.dispatch(
                Action::Request {
                    position: 1,
                    codes: false,
                },
                &d,
            )
        });
        assert!(view.error.is_none());
        assert!(named(&events, "request.created").is_empty());
        assert_eq!(info_names(&events), ["delivery.export_result"]);
        assert_eq!(
            named(&events, "delivery.export_result")[0]["result"],
            "cancelled"
        );

        // Fuente: aprobar y cancelar el guardado no es una decisión.
        unlock(&mut c, DesktopMode::Source, &d);
        d.open.borrow_mut().push_back(request.clone());
        let ticket = preview_id(run(&mut c, Action::ChooseExchange {}, &d));
        let (view, events) = capture(|| {
            c.dispatch(
                Action::Decide {
                    preview_id: ticket,
                    approve: true,
                    confirm_all: false,
                    codes: false,
                },
                &d,
            )
        });
        assert!(view.error.is_none());
        assert!(named(&events, "consent.decided").is_empty());
        assert_eq!(info_names(&events), ["delivery.export_result"]);
        assert_eq!(
            named(&events, "delivery.export_result")[0]["result"],
            "cancelled"
        );
        // Ahora sí se aprueba y se escribe la ampliación.
        d.open.borrow_mut().push_back(request);
        let ticket = preview_id(run(&mut c, Action::ChooseExchange {}, &d));
        let grant = temp.path().join("grant.slines");
        d.save.borrow_mut().push_back(grant.clone());
        let (view, events) = capture(|| {
            c.dispatch(
                Action::Decide {
                    preview_id: ticket,
                    approve: true,
                    confirm_all: false,
                    codes: false,
                },
                &d,
            )
        });
        assert!(view.error.is_none());
        assert_eq!(named(&events, "consent.decided").len(), 1);

        // Lector: abrir la ampliación y descartar la vista previa no incorpora nada.
        unlock(&mut c, DesktopMode::Viewer, &d);
        run(&mut c, Action::OpenCase { id: id.clone() }, &d);
        d.open.borrow_mut().push_back(grant.clone());
        let (view, events) = capture(|| c.dispatch(Action::ChooseExchange {}, &d));
        assert!(view.error.is_none());
        assert!(named(&events, "delivery.incorporated").is_empty());
        assert!(named(&events, "delivery.accepted").is_empty());
        assert_eq!(level(&events, "delivery.previewed"), ["DEBUG"]);
        assert_eq!(info_names(&events), ["exchange.opened"]);
        assert_eq!(named(&events, "exchange.opened")[0]["kind"], "grant");
        assert!(high(&events).is_empty());
        for event in events.iter().filter(|e| e["level"] == "INFO") {
            let message = event["message"].as_str().unwrap().to_lowercase();
            assert!(!message.contains("incorporad"), "{event}");
        }
        let (_, events) = capture(|| c.dispatch(Action::Discard {}, &d));
        assert!(named(&events, "delivery.incorporated").is_empty());
        assert!(info_names(&events).is_empty());
        let stored = c.vault.as_ref().unwrap().load_viewer(&id).unwrap();
        assert!(matches!(
            stored.visible_lines()[1],
            crate::VisibleLine::Private { position: 2 }
        ));

        // Aceptarla de verdad deja un único INFO de entrega aceptada.
        d.open.borrow_mut().push_back(grant);
        let ticket = preview_id(run(&mut c, Action::ChooseExchange {}, &d));
        let (view, events) =
            capture(|| c.dispatch(Action::AcceptDelivery { preview_id: ticket }, &d));
        assert!(view.error.is_none());
        assert_eq!(info_names(&events), ["delivery.accepted"]);
        assert_eq!(named(&events, "delivery.accepted")[0]["result"], "applied");
        assert_eq!(level(&events, "delivery.incorporated"), ["DEBUG"]);
        assert_eq!(level(&events, "delivery.accept_grant"), ["DEBUG"]);
        assert!(high(&events).is_empty());

        // Borrado: un único INFO, el del almacén, con las filas borradas.
        let (view, events) = capture(|| c.dispatch(Action::Delete { confirmed: true }, &d));
        assert!(view.error.is_none());
        assert_eq!(info_names(&events), ["case.delete"]);
        assert_eq!(named(&events, "case.delete")[0]["rows"], 1);
        assert_eq!(level(&events, "case.deleted"), ["DEBUG"]);
    }

    /// La misma entrega con un carácter de la firma exterior cambiado.
    fn tamper_signature(file: &std::path::Path) -> Vec<u8> {
        let mut envelope: Value = serde_json::from_slice(&std::fs::read(file).unwrap()).unwrap();
        let delivery = envelope["delivery"].as_str().unwrap().to_owned();
        let cut = delivery.len() - 12;
        let flipped = if delivery.as_bytes()[cut] == b'A' {
            "B"
        } else {
            "A"
        };
        envelope["delivery"] =
            format!("{}{flipped}{}", &delivery[..cut], &delivery[cut + 1..]).into();
        serde_json::to_vec(&envelope).unwrap()
    }

    #[test]
    fn diag_rejected_exchange_is_not_reported_as_opened() {
        let _serial = crate::vault::TEST_LOCK.lock().unwrap();
        let temp = tempfile::tempdir().unwrap();
        let d = dialogs();
        let mut c = Controller::new(temp.path().join("vaults"));
        exchange_until_request(&mut c, &d, temp.path());
        // Una entrega con la firma alterada supera el tipo, no la verificación.
        let tampered = temp.path().join("tampered.slines");
        std::fs::write(
            &tampered,
            tamper_signature(&temp.path().join("initial.slines")),
        )
        .unwrap();
        d.open.borrow_mut().push_back(tampered);
        let (view, events) = capture(|| c.dispatch(Action::ChooseExchange {}, &d));
        assert!(view.error.is_some());
        assert!(named(&events, "exchange.opened").is_empty());
        assert!(named(&events, "exchange.kind_rejected").is_empty());
        assert_eq!(level(&events, "signature.rejected"), ["WARN"]);
        assert!(info_names(&events).is_empty());
    }

    #[test]
    fn diag_stored_outbox_failing_its_checks_is_one_error() {
        let _serial = crate::vault::TEST_LOCK.lock().unwrap();
        let temp = tempfile::tempdir().unwrap();
        let d = dialogs();
        let mut c = Controller::new(temp.path().join("vaults"));
        let (id, _) = exchange_until_request(&mut c, &d, temp.path());
        unlock(&mut c, DesktopMode::Source, &d);
        let case = case_of(run(&mut c, Action::OpenCase { id }, &d));
        let operation = case.operations[0].0.clone();
        let tampered = tamper_signature(&temp.path().join("initial.slines"));
        for (bytes, step, code) in [
            (b"{}".to_vec(), "document", "PROTO_FORMAT"),
            (tampered, "verify", "PROTO_SIGNATURE"),
        ] {
            c.vault
                .as_ref()
                .unwrap()
                .test_connection()
                .execute("UPDATE outbox SET bytes=?1", [bytes])
                .unwrap();
            let (view, events) = capture(|| {
                c.dispatch(
                    Action::Retry {
                        operation: operation.clone(),
                    },
                    &d,
                )
            });
            assert!(view.error.is_some(), "{step}");
            assert_eq!(named(&events, "operation.completed")[0]["error_code"], code);
            let high = high(&events);
            assert_eq!(high.len(), 1, "{step}: {high:?}");
            assert_eq!(high[0]["level"], "ERROR");
            assert_eq!(high[0]["event_name"], "delivery.retry_mismatch");
            assert_eq!(high[0]["mode"], "source");
            assert_eq!(high[0]["step"], step);
            assert_eq!(high[0]["error_code"], code);
            assert_eq!(high[0]["operation"], "retry");
            for rejected in named(&events, "signature.rejected") {
                assert_eq!(rejected["level"], "DEBUG");
            }
        }
    }

    #[test]
    fn diag_consent_decision_receipt_mismatch_and_ticket_rejection() {
        let _serial = crate::vault::TEST_LOCK.lock().unwrap();
        let temp = tempfile::tempdir().unwrap();
        let d = dialogs();
        let mut c = Controller::new(temp.path().join("vaults"));
        let (id, request) = exchange_until_request(&mut c, &d, temp.path());

        // Cotejo del recibo: la discrepancia es un aviso con su código.
        let (view, events) = capture(|| c.dispatch(Action::Compare { id: "otro".into() }, &d));
        assert_eq!(
            view.error.as_deref(),
            Some("Los identificadores no coinciden. Confírmalo con la fuente")
        );
        let compared = named(&events, "receipt.compared");
        assert_eq!(compared.len(), 1);
        assert_eq!(compared[0]["result"], "mismatch");
        assert_eq!(compared[0]["level"], "WARN");
        assert_eq!(
            named(&events, "operation.completed")[0]["error_code"],
            "PROTO_COMPARE_MISMATCH"
        );
        let (view, events) = capture(|| c.dispatch(Action::Compare { id: id.clone() }, &d));
        assert!(view.error.is_none());
        let compared = named(&events, "receipt.compared");
        assert_eq!(compared[0]["result"], "matched");
        assert_eq!(compared[0]["level"], "INFO");

        // Vistas de consentimiento: ausente, distinta y caducada.
        unlock(&mut c, DesktopMode::Source, &d);
        let rejected = |c: &mut Controller, preview_id: String, reason: &str| {
            let (view, events) = capture(|| {
                c.dispatch(
                    Action::Decide {
                        preview_id,
                        approve: true,
                        confirm_all: false,
                        codes: false,
                    },
                    &d,
                )
            });
            assert_eq!(view.error.as_deref(), Some("Vuelve a revisar la selección"));
            let events_rejected = named(&events, "consent.ticket_rejected");
            assert_eq!(events_rejected.len(), 1);
            assert_eq!(events_rejected[0]["reason"], reason);
            assert_eq!(events_rejected[0]["level"], "WARN");
            assert_eq!(
                named(&events, "operation.completed")[0]["error_code"],
                "UI_TICKET"
            );
            assert!(named(&events, "consent.decided").is_empty());
        };
        rejected(&mut c, "sin-vista".into(), "missing");
        d.open.borrow_mut().push_back(request.clone());
        let (view, events) = capture(|| c.dispatch(Action::ChooseExchange {}, &d));
        let issued = named(&events, "consent.ticket_issued");
        assert_eq!(issued.len(), 1);
        assert_eq!(issued[0]["purpose"], "grant");
        assert_eq!(issued[0]["level"], "DEBUG");
        let _ = preview_id(view);
        rejected(&mut c, "otra-vista".into(), "mismatch");
        d.open.borrow_mut().push_back(request.clone());
        let ticket = preview_id(run(&mut c, Action::ChooseExchange {}, &d));
        c.ticket.as_mut().unwrap().created = SystemTime::now() - Duration::from_secs(121);
        rejected(&mut c, ticket, "expired");

        // Un tipo de archivo que no corresponde al modo es un aviso.
        d.open
            .borrow_mut()
            .push_back(temp.path().join("initial.slines"));
        let (view, events) = capture(|| c.dispatch(Action::ChooseExchange {}, &d));
        assert_eq!(
            view.error.as_deref(),
            Some("En este modo solo se abren peticiones")
        );
        let kind = named(&events, "exchange.kind_rejected");
        assert_eq!(kind.len(), 1);
        assert_eq!(kind[0]["level"], "WARN");
        assert_eq!(kind[0]["kind"], "initial");
        assert_eq!(kind[0]["mode"], "source");
        assert!(named(&events, "exchange.opened").is_empty());
        assert_eq!(
            named(&events, "operation.completed")[0]["error_code"],
            "UI_EXCHANGE_KIND"
        );

        // Decisión de consentimiento: denegar y después aprobar.
        for approve in [false, true] {
            d.open.borrow_mut().push_back(request.clone());
            let ticket = preview_id(run(&mut c, Action::ChooseExchange {}, &d));
            if approve {
                d.save
                    .borrow_mut()
                    .push_back(temp.path().join("grant.slines"));
            }
            let (view, events) = capture(|| {
                c.dispatch(
                    Action::Decide {
                        preview_id: ticket,
                        approve,
                        confirm_all: false,
                        codes: false,
                    },
                    &d,
                )
            });
            assert!(view.error.is_none(), "{}", view.error.unwrap_or_default());
            let decided = named(&events, "consent.decided");
            assert_eq!(decided.len(), 1);
            assert_eq!(decided[0]["approve"], approve);
            assert_eq!(decided[0]["level"], "INFO");
            assert_eq!(decided[0]["operation"], "decide");
            let export = named(&events, "delivery.export_result");
            assert_eq!(export.len(), 1);
            assert_eq!(
                export[0]["result"],
                if approve { "written" } else { "denied" }
            );
            assert_eq!(level(&events, "delivery.export_result"), ["INFO"]);
        }
    }

    // --- Borrado de pánico y frase de coacción ---

    const REAL: &str = "frase real sintética del escritorio";
    const DURESS: &str = "frase de coacción sintética escritorio";

    fn enter(
        c: &mut Controller,
        mode: DesktopMode,
        phrase: &str,
        create: bool,
        d: &Dialog,
    ) -> View {
        run(c, Action::SelectMode { mode }, d);
        c.dispatch(
            Action::Unlock {
                phrase: phrase.into(),
                confirmation: create.then(|| phrase.into()),
            },
            d,
        )
    }
    fn stored_case() -> SourceCase {
        let mut case = SourceCase::new(
            (1..=3)
                .map(|n| FrozenLine {
                    alias: "A".into(),
                    text: format!("MARCADOR_PRIVADO_COACCION {n}"),
                })
                .collect(),
            "Destino ficticio".into(),
        )
        .unwrap();
        case.decide(case.preview_initial(&[3]).unwrap(), true, false)
            .unwrap();
        case
    }
    /// Fuente con un expediente y frase de coacción, lector creado, todo bloqueado.
    fn coercible(c: &mut Controller, d: &Dialog) {
        assert!(enter(c, DesktopMode::Viewer, REAL, true, d).error.is_none());
        assert!(enter(c, DesktopMode::Source, REAL, true, d).error.is_none());
        c.vault
            .as_mut()
            .unwrap()
            .save_source(&stored_case())
            .unwrap();
        run(
            c,
            Action::SetDuress {
                current: REAL.into(),
                phrase: DURESS.into(),
                confirmation: DURESS.into(),
            },
            d,
        );
        run(c, Action::Lock {}, d);
    }
    /// Evento sin lo que cambia de una ejecución a otra.
    fn stable(events: &[Value]) -> Vec<Value> {
        events
            .iter()
            .cloned()
            .map(|mut event| {
                let fields = event.as_object_mut().unwrap();
                for volatile in ["timestamp", "correlation_id", "duration_ms"] {
                    assert!(fields.remove(volatile).is_some() || volatile == "duration_ms");
                }
                event
            })
            .collect()
    }
    fn listing(root: &std::path::Path) -> Vec<(String, u64)> {
        let mut files: Vec<(String, u64)> = std::fs::read_dir(root)
            .unwrap()
            .map(|e| {
                let e = e.unwrap();
                (
                    e.file_name().to_string_lossy().into_owned(),
                    e.metadata().unwrap().len(),
                )
            })
            .collect();
        files.sort();
        files
    }

    #[test]
    fn duress_unlock_matches_a_normal_unlock_in_view_log_and_disk() {
        let _serial = crate::vault::TEST_LOCK.lock().unwrap();
        let temp = tempfile::tempdir().unwrap();
        let d = dialogs();

        // Referencia: instalación nueva creada con esa frase y un desbloqueo corriente.
        let fresh_root = temp.path().join("nueva");
        let mut fresh = Controller::new(fresh_root.clone());
        let created = enter(&mut fresh, DesktopMode::Source, DURESS, true, &d);
        assert!(created.error.is_none());
        run(&mut fresh, Action::Lock {}, &d);
        run(
            &mut fresh,
            Action::SelectMode {
                mode: DesktopMode::Source,
            },
            &d,
        );
        let (normal, normal_events) = capture(|| {
            fresh.dispatch(
                Action::Unlock {
                    phrase: DURESS.into(),
                    confirmation: None,
                },
                &d,
            )
        });
        assert!(normal.error.is_none());

        let root = temp.path().join("coaccionada");
        let mut c = Controller::new(root.clone());
        coercible(&mut c, &d);
        let screen = run(
            &mut c,
            Action::SelectMode {
                mode: DesktopMode::Source,
            },
            &d,
        );
        assert!(matches!(screen.screen, Screen::Unlock { exists: true }));
        let (coerced, coerced_events) = capture(|| {
            c.dispatch(
                Action::Unlock {
                    phrase: DURESS.into(),
                    confirmation: None,
                },
                &d,
            )
        });

        // Misma pantalla que un desbloqueo corriente y que una creación reciente.
        let json = |view: &View| serde_json::to_value(view).unwrap();
        assert_eq!(json(&coerced), json(&normal));
        assert_eq!(json(&coerced), json(&created));
        assert!(matches!(&coerced.screen, Screen::Cases { cases, .. } if cases.is_empty()));
        assert!(!coerced.locked);

        // Mismo registro, evento a evento, y ninguna palabra que lo delate.
        assert_eq!(stable(&coerced_events), stable(&normal_events));
        assert!(!named(&coerced_events, "vault.open").is_empty());
        let all = serde_json::to_string(&coerced_events)
            .unwrap()
            .to_lowercase();
        for word in ["duress", "coac", "wipe", "panic", "create", "[redacted]"] {
            assert!(!all.contains(word), "{word}");
        }

        // Mismo disco: nombres y tamaños. El lector ha desaparecido.
        assert_eq!(listing(&root), listing(&fresh_root));
        let bytes = std::fs::read(root.join("source.db")).unwrap();
        assert!(
            !bytes
                .windows(b"MARCADOR_PRIVADO".len())
                .any(|w| w == b"MARCADOR_PRIVADO")
        );

        // La frase real ya no abre; la de coacción abre el almacén vacío.
        run(&mut c, Action::Lock {}, &d);
        let view = enter(&mut c, DesktopMode::Source, REAL, false, &d);
        assert_eq!(view.error.as_deref(), Some("No se puede abrir el almacén"));
        let view = enter(&mut c, DesktopMode::Source, DURESS, false, &d);
        assert!(view.error.is_none());
        let view = run(
            &mut c,
            Action::SelectMode {
                mode: DesktopMode::Viewer,
            },
            &d,
        );
        assert!(matches!(view.screen, Screen::Unlock { exists: false }));

        // Tras una coacción el registro sigue anotando las creaciones corrientes.
        let (view, events) = capture(|| {
            c.dispatch(
                Action::Unlock {
                    phrase: REAL.into(),
                    confirmation: Some(REAL.into()),
                },
                &d,
            )
        });
        assert!(view.error.is_none());
        assert_eq!(named(&events, "vault.create").len(), 1);
    }

    #[test]
    fn real_and_wrong_phrases_behave_as_before_with_a_duress_phrase_set() {
        let _serial = crate::vault::TEST_LOCK.lock().unwrap();
        let temp = tempfile::tempdir().unwrap();
        let d = dialogs();
        let root = temp.path().join("vaults");
        let mut c = Controller::new(root.clone());
        coercible(&mut c, &d);

        // Referencia de una frase incorrecta sin frase de coacción configurada.
        let plain_root = temp.path().join("simple");
        let mut plain = Controller::new(plain_root);
        assert!(
            enter(&mut plain, DesktopMode::Source, REAL, true, &d)
                .error
                .is_none()
        );
        run(&mut plain, Action::Lock {}, &d);
        let wrong = |c: &mut Controller| {
            run(
                c,
                Action::SelectMode {
                    mode: DesktopMode::Source,
                },
                &d,
            );
            capture(|| {
                c.dispatch(
                    Action::Unlock {
                        phrase: "otra frase sintética que no abre".into(),
                        confirmation: None,
                    },
                    &d,
                )
            })
        };
        let (expected, expected_events) = wrong(&mut plain);
        let before = listing(&root);
        let (view, events) = wrong(&mut c);
        assert_eq!(view.error.as_deref(), Some("No se puede abrir el almacén"));
        assert_eq!(view.error, expected.error);
        assert!(view.locked);
        assert_eq!(stable(&events), stable(&expected_events));
        assert_eq!(named(&events, "vault.key_rejected").len(), 1);
        assert_eq!(listing(&root), before);

        // La frase real abre el almacén con su expediente, las veces que haga falta.
        for _ in 0..2 {
            let view = enter(&mut c, DesktopMode::Source, REAL, false, &d);
            assert!(view.error.is_none());
            assert!(matches!(&view.screen, Screen::Cases { cases, .. } if cases.len() == 1));
            run(&mut c, Action::Lock {}, &d);
        }
        let view = enter(&mut c, DesktopMode::Viewer, REAL, false, &d);
        assert!(view.error.is_none());
    }

    #[test]
    fn duress_that_cannot_finish_looks_like_a_wrong_phrase() {
        let _serial = crate::vault::TEST_LOCK.lock().unwrap();
        let temp = tempfile::tempdir().unwrap();
        let d = dialogs();
        let root = temp.path().join("vaults");
        let mut c = Controller::new(root.clone());
        coercible(&mut c, &d);
        let plain_root = temp.path().join("simple");
        let mut plain = Controller::new(plain_root);
        assert!(
            enter(&mut plain, DesktopMode::Source, REAL, true, &d)
                .error
                .is_none()
        );
        run(&mut plain, Action::Lock {}, &d);
        run(
            &mut plain,
            Action::SelectMode {
                mode: DesktopMode::Source,
            },
            &d,
        );
        let (expected, expected_events) = capture(|| {
            plain.dispatch(
                Action::Unlock {
                    phrase: DURESS.into(),
                    confirmation: None,
                },
                &d,
            )
        });

        // Otra sesión mantiene abierto el lector: su destrucción no puede completarse.
        let other = Vault::unlock(
            &root.join("viewer.db"),
            Mode::Viewer,
            Zeroizing::new(REAL.into()),
        )
        .unwrap();
        run(
            &mut c,
            Action::SelectMode {
                mode: DesktopMode::Source,
            },
            &d,
        );
        let (view, events) = capture(|| {
            c.dispatch(
                Action::Unlock {
                    phrase: DURESS.into(),
                    confirmation: None,
                },
                &d,
            )
        });
        assert_eq!(view.error, expected.error);
        assert!(view.locked);
        assert_eq!(stable(&events), stable(&expected_events));
        // El almacén del modo actual se destruyó aunque el otro siguiera ocupado.
        assert!(!root.join("source.db").exists());
        other.lock();
    }

    #[test]
    fn duress_settings_leave_no_log_and_need_an_open_vault() {
        let _serial = crate::vault::TEST_LOCK.lock().unwrap();
        let temp = tempfile::tempdir().unwrap();
        let d = dialogs();
        let mut c = Controller::new(temp.path().join("vaults"));
        let set = |current: &str, phrase: &str, confirmation: &str| Action::SetDuress {
            current: current.into(),
            phrase: phrase.into(),
            confirmation: confirmation.into(),
        };
        run(
            &mut c,
            Action::SelectMode {
                mode: DesktopMode::Source,
            },
            &d,
        );
        let (view, events) = capture(|| c.dispatch(set(REAL, DURESS, DURESS), &d));
        assert_eq!(view.error.as_deref(), Some("Desbloquea el almacén"));
        assert!(c.dispatch(Action::ClearDuress {}, &d).error.is_some());
        // Solo la denegación genérica por bloqueo, sin nombre de operación.
        assert_eq!(events.len(), 1);
        assert_eq!(events[0]["event_name"], "session.guard_denied");
        assert!(events[0].get("operation").is_none());

        assert!(
            enter(&mut c, DesktopMode::Source, REAL, true, &d)
                .error
                .is_none()
        );
        let (views, events) = capture(|| {
            [
                c.dispatch(set(REAL, DURESS, DURESS), &d),
                c.dispatch(set("otra frase sintética que no abre", DURESS, DURESS), &d),
                c.dispatch(set(REAL, REAL, REAL), &d),
                c.dispatch(set(REAL, DURESS, "otra confirmación distinta"), &d),
                c.dispatch(set(REAL, "corta", "corta"), &d),
                c.dispatch(Action::ClearDuress {}, &d),
                c.dispatch(set(REAL, DURESS, DURESS), &d),
            ]
        });
        assert!(events.is_empty(), "{events:?}");
        let errors: Vec<Option<&str>> = views.iter().map(|v| v.error.as_deref()).collect();
        assert_eq!(
            errors,
            [
                None,
                Some("La frase actual del almacén no es correcta"),
                Some("La frase de coacción debe ser distinta de la frase del almacén"),
                Some("Revisa la frase y su confirmación (15 caracteres a 512 bytes)"),
                Some("Revisa la frase y su confirmación (15 caracteres a 512 bytes)"),
                None,
                None,
            ]
        );
        // Las vistas no devuelven ninguna frase.
        let shown = serde_json::to_string(&views.to_vec()).unwrap();
        assert!(!shown.contains(REAL) && !shown.contains(DURESS));
        assert!(!views[0].locked);
    }

    #[test]
    fn panic_wipe_from_open_vault_and_lock_screen_leaves_a_fresh_install() {
        let _serial = crate::vault::TEST_LOCK.lock().unwrap();
        let temp = tempfile::tempdir().unwrap();
        let d = dialogs();
        let root = temp.path().join("vaults");
        let mut c = Controller::new(root.clone());
        let fresh = serde_json::to_value(c.view()).unwrap();
        let wipe = |scope| Action::Panic {
            scope,
            confirmed: true,
        };

        // Sin modo elegido no hay «almacén actual».
        let (view, events) = capture(|| c.dispatch(wipe(WipeScope::Current), &d));
        assert_eq!(view.error.as_deref(), Some("Elige un modo"));
        assert_eq!(
            named(&events, "operation.completed")[0]["error_code"],
            "UI_MODE"
        );

        coercible(&mut c, &d);
        assert!(
            enter(&mut c, DesktopMode::Source, REAL, false, &d)
                .error
                .is_none()
        );
        c.draft = Some(vec![FrozenLine {
            alias: "A".into(),
            text: "BORRADOR_PRIVADO".into(),
        }]);
        let before = listing(&root);
        assert_eq!(before.len(), 6);

        // Sin confirmación no se borra nada y el almacén sigue abierto.
        let (view, events) = capture(|| {
            c.dispatch(
                Action::Panic {
                    scope: WipeScope::All,
                    confirmed: false,
                },
                &d,
            )
        });
        assert_eq!(
            view.error.as_deref(),
            Some("Confirma el borrado para continuar")
        );
        assert!(!view.locked);
        assert_eq!(listing(&root), before);
        assert_eq!(level(&events, "vault.wipe_refused"), ["WARN"]);
        assert!(named(&events, "vault.wiped").is_empty());

        // Con el almacén abierto: solo el modo actual.
        let (view, events) = capture(|| c.dispatch(wipe(WipeScope::Current), &d));
        assert!(view.error.is_none());
        assert_eq!(serde_json::to_value(&view).unwrap(), fresh);
        assert!(c.vault.is_none() && c.draft.is_none() && c.mode.is_none());
        let names: Vec<String> = listing(&root).into_iter().map(|(name, _)| name).collect();
        assert_eq!(names, ["viewer.db", "viewer.db.guard", "viewer.db.lock"]);
        assert_eq!(level(&events, "vault.wiped"), ["INFO"]);
        assert_eq!(named(&events, "vault.close").len(), 1);
        let done = named(&events, "operation.completed");
        assert_eq!(done[0]["operation"], "panic");
        assert_eq!(done[0]["outcome"], "ok");
        let all = serde_json::to_string(&events).unwrap();
        assert!(!all.contains("[redacted]") && !all.contains(".db"));

        // El modo borrado vuelve a ofrecer la creación, con cualquier frase.
        let view = run(
            &mut c,
            Action::SelectMode {
                mode: DesktopMode::Source,
            },
            &d,
        );
        assert!(matches!(view.screen, Screen::Unlock { exists: false }));

        // Desde la pantalla de bloqueo del lector, sin frase: todo.
        let view = run(
            &mut c,
            Action::SelectMode {
                mode: DesktopMode::Viewer,
            },
            &d,
        );
        assert!(matches!(view.screen, Screen::Unlock { exists: true }));
        let view = run(&mut c, wipe(WipeScope::All), &d);
        assert_eq!(serde_json::to_value(&view).unwrap(), fresh);
        assert!(!root.exists());
        // Repetirlo sobre una instalación vacía no falla ni crea nada.
        run(&mut c, wipe(WipeScope::All), &d);
        assert!(!root.exists());
        let view = enter(&mut c, DesktopMode::Viewer, DURESS, true, &d);
        assert!(view.error.is_none());
        assert!(matches!(&view.screen, Screen::Cases { cases, .. } if cases.is_empty()));
    }

    #[test]
    fn panic_wipe_that_cannot_finish_says_so_and_can_be_repeated() {
        let _serial = crate::vault::TEST_LOCK.lock().unwrap();
        let temp = tempfile::tempdir().unwrap();
        let d = dialogs();
        let root = temp.path().join("vaults");
        let mut c = Controller::new(root.clone());
        coercible(&mut c, &d);
        // Otra sesión mantiene abierto el lector.
        let other = Vault::unlock(
            &root.join("viewer.db"),
            Mode::Viewer,
            Zeroizing::new(REAL.into()),
        )
        .unwrap();
        let wipe = Action::Panic {
            scope: WipeScope::All,
            confirmed: true,
        };
        let (view, events) = capture(|| c.dispatch(wipe, &d));
        assert_eq!(
            view.error.as_deref(),
            Some("El almacén está abierto en otra sesión")
        );
        assert!(matches!(view.screen, Screen::Home {}));
        assert!(named(&events, "vault.wiped").is_empty());
        assert_eq!(
            named(&events, "operation.completed")[0]["error_code"],
            "VAULT_LOCKED"
        );
        // Lo que sí pudo borrarse se borró; lo ocupado sigue intacto y abierto.
        assert!(!root.join("source.db").exists());
        assert!(other.list_cases(0).is_ok());
        other.lock();
        run(
            &mut c,
            Action::Panic {
                scope: WipeScope::All,
                confirmed: true,
            },
            &d,
        );
        assert!(!root.exists());
    }
}
