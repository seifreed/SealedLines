//! Controlador local sin ventana. React solo recibe proyecciones por lista positiva.
use crate::{
    Comparison, Document, FrozenLine, SourceCase, SourcePreview, ViewerCase, VisibleLine,
    app::{self, AppError, ExportResult, Output},
    codes::{self, Assembler, CodeError, Matrix, Progress},
    duress::{self, DuressError},
    limits::TEXT_LIMIT,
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
                text: r.text.chars().take(TEXT_LIMIT).collect(),
                truncated: r.text.chars().nth(TEXT_LIMIT).is_some(),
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
mod tests;
