//! Controlador local sin ventana. React solo recibe proyecciones por lista positiva.
use crate::{
    Comparison, Document, FrozenLine, SourceCase, SourcePreview, ViewerCase, VisibleLine,
    app::{self, ExportResult},
    read_compact, read_document,
    transcript::{ImportSession, RangeReview, Warning},
    vault::{Mode, Vault},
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
    },
    ChooseExchange {},
    AcceptDelivery {
        preview_id: String,
    },
    Decide {
        preview_id: String,
        approve: bool,
        confirm_all: bool,
    },
    Request {
        position: u16,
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
        profile: String,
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
            screen: Screen::Home {},
            message: String::new(),
            last_activity: SystemTime::now(),
        }
    }
    pub fn view(&mut self) -> View {
        self.check_time();
        self.projection(None)
    }
    fn projection(&self, error: Option<String>) -> View {
        View {
            mode: self.mode,
            locked: self.vault.is_none(),
            screen: self.screen.clone(),
            message: self.message.clone(),
            error,
        }
    }
    pub fn lock(&mut self) {
        self.vault = None;
        self.import = None;
        self.range = None;
        self.draft = None;
        self.ticket = None;
        self.current = None;
        self.demo = None;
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
        if self.vault.is_some()
            && SystemTime::now()
                .duration_since(self.last_activity)
                .map_or(true, |d| d >= Duration::from_secs(300))
        {
            self.lock();
        }
    }
    fn path(&self) -> Result<PathBuf, String> {
        Ok(self.root.join(match self.mode.ok_or("Elige un modo")? {
            DesktopMode::Source => "source.db",
            DesktopMode::Viewer => "viewer.db",
        }))
    }
    fn vault(&mut self) -> Result<&mut Vault, String> {
        self.check_time();
        self.vault
            .as_mut()
            .ok_or_else(|| "Desbloquea el almacén".into())
    }
    fn role(&mut self, mode: DesktopMode) -> Result<(), String> {
        self.vault()?;
        if self.mode != Some(mode) {
            return Err("Esta operación pertenece al otro modo".into());
        }
        Ok(())
    }
    fn id(&self) -> Result<String, String> {
        self.current
            .clone()
            .ok_or_else(|| "Abre un expediente".into())
    }
    pub fn dispatch(&mut self, action: Action, dialogs: &dyn Dialogs) -> View {
        self.check_time();
        if !matches!(action, Action::Status {}) {
            self.last_activity = SystemTime::now();
        }
        match self.handle(action, dialogs) {
            Ok(()) => self.projection(None),
            Err(error) => self.projection(Some(error)),
        }
    }
    fn ticket(&mut self, id: &str) -> Result<Pending, String> {
        let ticket = self.ticket.take().ok_or("Vuelve a revisar la selección")?;
        if ticket.id != id
            || SystemTime::now()
                .duration_since(ticket.created)
                .map_or(true, |d| d >= Duration::from_secs(120))
        {
            return Err("Vuelve a revisar la selección".into());
        }
        Ok(ticket.pending)
    }
    fn show_ticket(&mut self, pending: Pending, mut view: PreviewView) {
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
    fn list(&mut self, page: usize) -> Result<(), String> {
        self.ticket = None;
        self.current = None;
        let mode = self.mode;
        let vault = self.vault()?;
        let mut cases = Vec::new();
        for id in vault.list_cases(page).map_err(text)? {
            let label = if mode == Some(DesktopMode::Source) {
                vault
                    .load_source(&id)
                    .map_err(text)?
                    .recipient_label()
                    .to_owned()
            } else {
                format!("Recibo {}…", &id[..8])
            };
            cases.push(CaseSummary { id, label });
        }
        self.screen = Screen::Cases { page, cases };
        Ok(())
    }
    fn open_case(&mut self, id: String) -> Result<(), String> {
        let mode = self.mode;
        let vault = self.vault()?;
        let operations = vault.operations(&id).map_err(text)?;
        let case = if mode == Some(DesktopMode::Source) {
            let source = vault.load_source(&id).map_err(text)?;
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
            let viewer = vault.load_viewer(&id).map_err(text)?;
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
    fn review_page(&mut self, page: usize, query: &str) -> Result<(), String> {
        self.role(DesktopMode::Source)?;
        let import = self.import.as_ref().ok_or("Importa un TXT")?;
        let skip = page.checked_mul(100).ok_or("Página fuera de límites")?;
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
            .collect();
        self.screen = Screen::Import {
            page,
            total: import.records().len(),
            profile: format!("{:?}", import.profile()),
            rows,
        };
        Ok(())
    }
    fn finish_export(&mut self, result: ExportResult) -> Result<(), String> {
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
        }
        Ok(())
    }
    fn handle(&mut self, action: Action, dialogs: &dyn Dialogs) -> Result<(), String> {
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
                    return Err("Bloquea el almacén antes de abrir otro".into());
                }
                crate::privacy::directory(&self.root)
                    .map_err(|_| "No se puede preparar el directorio privado")?;
                let path = self.path()?;
                let mode = self.mode.ok_or("Elige un modo")?.core();
                self.vault = Some(if path.exists() {
                    Vault::unlock(&path, mode, phrase).map_err(text)?
                } else {
                    Vault::create(
                        &path,
                        mode,
                        phrase,
                        confirmation.ok_or("Repite la frase para crear el almacén")?,
                    )
                    .map_err(text)?
                });
                self.message = "Almacén abierto. La frase no tiene recuperación remota".into();
                self.list(0)?;
            }
            Action::List { page } => self.list(page)?,
            Action::OpenCase { id } => self.open_case(id)?,
            Action::Import {} => {
                self.role(DesktopMode::Source)?;
                let path = dialogs.open(true);
                self.vault()?;
                if let Some(path) = path {
                    let import = app::read_transcript(&path).map_err(text)?;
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
                    .ok_or("Importa un TXT")?
                    .mark_barrier(record)
                    .map_err(text)?;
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
                    .ok_or("Importa un TXT")?
                    .review_range(start, end)
                    .map_err(text)?;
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
                    return Err("Confirma los límites, participantes y advertencias".into());
                }
                let review = self.range.take().ok_or("Revisa el tramo")?;
                let import = self.import.take().ok_or("Importa un TXT")?;
                let rows = import
                    .accept(review, boundaries, participants, warnings)
                    .map_err(text)?;
                self.screen = Screen::Draft {
                    lines: private_lines(&rows),
                };
                self.draft = Some(rows);
            }
            Action::PreviewInitial { label, slots } => {
                self.role(DesktopMode::Source)?;
                self.ticket = None;
                let source = SourceCase::new(
                    self.draft.as_ref().ok_or("Prepara un tramo")?.clone(),
                    label,
                )
                .map_err(text)?;
                let preview = source.preview_initial(&slots).map_err(text)?;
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
            } => {
                self.vault()?;
                let path = dialogs.save("entrega.slines");
                self.vault()?;
                let pending = self.ticket(&preview_id)?;
                let result = match pending {
                    Pending::Initial { source, preview } => {
                        self.role(DesktopMode::Source)?;
                        app::commit_initial(
                            self.vault()?,
                            *source,
                            preview,
                            path.as_deref(),
                            confirm_all,
                        )
                        .map_err(text)?
                    }
                    Pending::Retry { id, operation } => {
                        app::retry_export(self.vault()?, &id, &operation, path.as_deref())
                            .map_err(text)?
                    }
                    _ => return Err("La vista no corresponde a esta decisión".into()),
                };
                self.finish_export(result)?;
            }
            Action::ChooseExchange {} => {
                self.vault()?;
                let path = dialogs.open(false);
                self.vault()?;
                if let Some(path) = path {
                    let bytes = app::read_exchange(&path).map_err(text)?;
                    let envelope = read_document(Document::Envelope, &bytes).map_err(text)?;
                    let kind = envelope["kind"].as_str().ok_or("Formato incompatible")?;
                    if self.mode == Some(DesktopMode::Source) {
                        self.role(DesktopMode::Source)?;
                        if kind != "request" {
                            return Err("En este modo solo se abren peticiones".into());
                        }
                        let id = envelope["receiptId"]
                            .as_str()
                            .ok_or("Referencia inválida")?
                            .to_owned();
                        let source = self.vault()?.load_source(&id).map_err(text)?;
                        let preview = source.preview_request(&bytes).map_err(text)?;
                        let view = Self::source_preview(&source, &preview, "grant");
                        self.current = Some(id.clone());
                        self.show_ticket(Pending::Grant { id, preview }, view);
                    } else {
                        self.role(DesktopMode::Viewer)?;
                        let (id, positions, initial) = if kind == "initial" {
                            let verified = verify_initial(&bytes).map_err(text)?;
                            (verified.receipt_id().to_owned(), verified.positions(), true)
                        } else if kind == "grant" {
                            let (_, payload) = read_compact(
                                envelope["delivery"].as_str().ok_or("Entrega inválida")?,
                            )
                            .map_err(text)?;
                            let payload =
                                read_document(Document::Delivery, &payload).map_err(text)?;
                            let id = payload["receiptId"]
                                .as_str()
                                .ok_or("Referencia inválida")?
                                .to_owned();
                            let mut candidate = self.vault()?.load_viewer(&id).map_err(text)?;
                            candidate.incorporate(&bytes).map_err(text)?;
                            let positions = payload["slots"]
                                .as_array()
                                .ok_or("Posiciones inválidas")?
                                .iter()
                                .map(|n| n.as_u64().unwrap_or(0) as u16)
                                .collect();
                            (id, positions, false)
                        } else {
                            return Err("En este modo solo se abren entregas o ampliaciones".into());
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
                }
            }
            Action::AcceptDelivery { preview_id } => {
                self.role(DesktopMode::Viewer)?;
                let Pending::Delivery { id, bytes, initial } = self.ticket(&preview_id)? else {
                    return Err("Revisa la entrega".into());
                };
                let mut added = Vec::new();
                if initial {
                    app::accept_initial(self.vault()?, &bytes).map_err(text)?;
                    self.message="La firma coincide con la clave incluida. Todavía no has cotejado el recibo con la fuente".into();
                } else {
                    let result = app::accept_grant(self.vault()?, &id, &bytes).map_err(text)?;
                    if result == crate::ImportResult::Applied {
                        let envelope = read_document(Document::Envelope, &bytes).map_err(text)?;
                        let (_, payload) =
                            read_compact(envelope["delivery"].as_str().ok_or("Entrega inválida")?)
                                .map_err(text)?;
                        let payload = read_document(Document::Delivery, &payload).map_err(text)?;
                        added = payload["slots"]
                            .as_array()
                            .ok_or("Posiciones inválidas")?
                            .iter()
                            .map(|n| n.as_u64().unwrap_or(0) as u16)
                            .collect();
                        self.message =
                            format!("El mensaje {:02} coincide con el recibo inicial", added[0]);
                    } else {
                        self.message =
                            "Ya se había comprobado. No se ha modificado el expediente".into();
                    }
                }
                self.open_case(id)?;
                if let Screen::Case { case } = &mut self.screen {
                    case.new_positions = added;
                }
            }
            Action::Decide {
                preview_id,
                approve,
                confirm_all,
            } => {
                self.role(DesktopMode::Source)?;
                let path = if approve {
                    dialogs.save("ampliacion.slines")
                } else {
                    None
                };
                self.vault()?;
                let Pending::Grant { id, preview } = self.ticket(&preview_id)? else {
                    return Err("Revisa la petición".into());
                };
                let result = app::decide_request(
                    self.vault()?,
                    &id,
                    preview,
                    approve,
                    path.as_deref(),
                    confirm_all,
                )
                .map_err(text)?;
                self.finish_export(result)?;
            }
            Action::Request { position } => {
                self.role(DesktopMode::Viewer)?;
                let id = self.id()?;
                let path = dialogs.save("solicitud.slines");
                self.vault()?;
                let result = app::make_request(self.vault()?, &id, position, path.as_deref())
                    .map_err(text)?;
                self.finish_export(result)?;
            }
            Action::Compare { id } => {
                self.role(DesktopMode::Viewer)?;
                let case_id = self.id()?;
                let mut case = self.vault()?.load_viewer(&case_id).map_err(text)?;
                let result = case.compare_receipt(&id);
                self.vault()?.save_viewer(&case).map_err(text)?;
                self.open_case(case_id)?;
                result.map_err(text)?;
            }
            Action::CancelRequest { position } => {
                self.role(DesktopMode::Viewer)?;
                let id = self.id()?;
                let mut case = self.vault()?.load_viewer(&id).map_err(text)?;
                case.cancel_request(position).map_err(text)?;
                self.vault()?.save_viewer(&case).map_err(text)?;
                self.open_case(id)?;
            }
            Action::ReactivateRequest { position } => {
                self.role(DesktopMode::Viewer)?;
                let id = self.id()?;
                let mut case = self.vault()?.load_viewer(&id).map_err(text)?;
                case.reactivate_request(position).map_err(text)?;
                self.vault()?.save_viewer(&case).map_err(text)?;
                self.open_case(id)?;
            }
            Action::Retry { operation } => {
                let id = self.id()?;
                let bytes = self.vault()?.outbox(&id, &operation).map_err(text)?;
                let envelope = read_document(Document::Envelope, &bytes).map_err(text)?;
                let (positions, lines) = if envelope["kind"] == "request" {
                    (
                        vec![envelope["slot"].as_u64().ok_or("Posición inválida")? as u16],
                        Vec::new(),
                    )
                } else {
                    let source = self.vault()?.load_source(&id).map_err(text)?;
                    let verified = crate::viewer::verify(
                        &envelope,
                        &read_document(
                            Document::Envelope,
                            &source.retry_export(None).map_err(text)?,
                        )
                        .map_err(text)?["key"],
                    )
                    .map_err(text)?;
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
                self.vault()?.delete_case(&id, confirmed).map_err(text)?;
                self.message="Expediente eliminado solo de este almacén. Las copias compartidas permanecen fuera de tu control".into();
                self.list(0)?;
            }
            Action::ShareAgain {} => {
                self.role(DesktopMode::Source)?;
                let id = self.id()?;
                let rows = self
                    .vault()?
                    .load_source(&id)
                    .map_err(text)?
                    .private_lines()
                    .to_vec();
                self.draft = Some(rows.clone());
                self.ticket = None;
                self.screen = Screen::Draft {
                    lines: private_lines(&rows),
                };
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
                )
                .map_err(text)?;
                let initial = source
                    .decide(source.preview_initial(&[3]).map_err(text)?, true, false)
                    .map_err(text)?
                    .ok_or("No se pudo crear el ejemplo")?;
                let viewer =
                    ViewerCase::open(verify_initial(&initial).map_err(text)?).map_err(text)?;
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
                    files: vec![String::from_utf8(initial).map_err(text)?],
                    source,
                    viewer,
                    request: None,
                    stage: 0,
                });
                self.message = "Conversación ficticia en memoria. No se guarda ni exporta".into();
            }
            Action::DemoRecipient {} => {
                let demo = self.demo.as_ref().ok_or("Abre el ejemplo ficticio")?;
                let Screen::Demo { files, .. } = &mut self.screen else {
                    return Err("Abre el ejemplo ficticio".into());
                };
                let mut known = demo.files.clone();
                if let Some(request) = &demo.request {
                    known.push(String::from_utf8(request.clone()).map_err(text)?);
                }
                *files = Some(known);
            }
            Action::DemoCheck { different_receipt } => {
                use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD as B64};
                let demo = self.demo.as_mut().ok_or("Abre el ejemplo ficticio")?;
                if demo.stage != 2 {
                    return Err("Autoriza primero el contexto ficticio".into());
                }
                let bytes = if different_receipt {
                    let mut other = SourceCase::new(
                        demo.source.private_lines().to_vec(),
                        "Otro destinatario ficticio".into(),
                    )
                    .map_err(text)?;
                    other
                        .decide(other.preview_initial(&[3]).map_err(text)?, true, false)
                        .map_err(text)?
                        .ok_or("Entrega ausente")?
                } else {
                    // Se modifica el texto divulgado sin volver a firmar la copia sintética.
                    let mut envelope = read_document(
                        Document::Envelope,
                        demo.files.last().ok_or("Entrega ausente")?.as_bytes(),
                    )
                    .map_err(text)?;
                    let delivery = envelope["delivery"].as_str().ok_or("Entrega inválida")?;
                    let (_, payload) = read_compact(delivery).map_err(text)?;
                    let mut payload = read_document(Document::Delivery, &payload).map_err(text)?;
                    let mut parts: Vec<String> = payload["presentation"]
                        .as_str()
                        .ok_or("Presentación inválida")?
                        .split('~')
                        .map(str::to_owned)
                        .collect();
                    let mut disclosure: serde_json::Value =
                        serde_json::from_slice(&B64.decode(&parts[1]).map_err(text)?)
                            .map_err(text)?;
                    disclosure[2]["text"] = "Texto ficticio cambiado después de firmar".into();
                    parts[1] = B64.encode(serde_json::to_vec(&disclosure).map_err(text)?);
                    payload["presentation"] = parts.join("~").into();
                    let mut compact: Vec<String> = delivery.split('.').map(str::to_owned).collect();
                    compact[1] = B64.encode(serde_json::to_vec(&payload).map_err(text)?);
                    envelope["delivery"] = compact.join(".").into();
                    serde_json::to_vec(&envelope).map_err(text)?
                };
                let before = demo.viewer.snapshot().map_err(text)?;
                let result = demo.viewer.incorporate(&bytes);
                if result.is_ok() || *before != *demo.viewer.snapshot().map_err(text)? {
                    return Err("El ensayo no ha conservado la lectura válida".into());
                }
                self.message = if different_receipt {
                    "El verificador rechazó el otro recibo. Se conserva la última lectura válida y su referencia"
                } else {
                    "El verificador rechazó la copia modificada. Se conserva la última lectura válida. Los cambios anteriores a la primera firma quedan fuera de esta comprobación"
                }.into();
                if let Screen::Demo { files, .. } = &mut self.screen {
                    *files = None;
                }
            }
            Action::DemoStep { approve } => {
                let demo = self.demo.as_mut().ok_or("Abre el ejemplo ficticio")?;
                if demo.stage == 0 {
                    demo.request = Some(demo.viewer.make_request(2).map_err(text)?);
                    demo.stage = 1;
                    let preview = demo
                        .source
                        .preview_request(demo.request.as_ref().ok_or("Petición ausente")?)
                        .map_err(text)?;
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
                    let preview = demo
                        .source
                        .preview_request(demo.request.as_ref().ok_or("Petición ausente")?)
                        .map_err(text)?;
                    let grant = demo.source.decide(preview, approve, false).map_err(text)?;
                    if let Some(grant) = grant {
                        demo.viewer.incorporate(&grant).map_err(text)?;
                        demo.files.push(String::from_utf8(grant).map_err(text)?);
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
            }
        }
        Ok(())
    }
}
fn text(error: impl std::fmt::Display) -> String {
    error.to_string()
}
fn warning(w: &Warning) -> String {
    match w {
        Warning::Continuation => "Mensaje con continuaciones: revisa sus límites",
        Warning::AmbiguousDate => "Fecha ambigua: se interpreta día/mes",
        Warning::ClockBackwards => "La hora retrocede: se conserva el orden del TXT",
        Warning::MultipleDelimiters => "Varios delimitadores: confirma dónde comienza el cuerpo",
        Warning::Invisible => "Hay caracteres invisibles o bidireccionales",
        Warning::SimilarLabels => "Hay etiquetas parecidas: no se fusionan participantes",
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
                    confirm_all: false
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
        run(&mut c, Action::Request { position: 2 }, &d);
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
                    confirm_all: true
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
}
