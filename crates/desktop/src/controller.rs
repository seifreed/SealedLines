//! Estado de la ventana, despacho de acciones y proyección hacia la interfaz.
use super::{
    LOG_TARGET,
    action::Action,
    failure::Failure,
    handlers::codes::Scan,
    session::{Focus, Session},
    view::{Limits, Screen, View},
};
use sealedlines_app::{
    demo::Demo,
    ports::{Clock, ExchangeFiles, StoreGate},
};
use sealedlines_protocol::{
    FrozenLine,
    transcript::{ImportSession, RangeReview},
};
use std::path::PathBuf;

/// Diálogos nativos de archivo, que solo puede abrir quien tiene la ventana.
pub trait Dialogs {
    fn open(&self, transcript: bool) -> Option<PathBuf>;
    fn save(&self, name: &str) -> Option<PathBuf>;
}

/// Adaptadores del sistema que el controlador recibe ya construidos: los
/// compone quien arranca la aplicación.
pub struct Adapters {
    pub gate: Box<dyn StoreGate + Send>,
    pub files: Box<dyn ExchangeFiles + Send>,
    pub clock: Box<dyn Clock + Send>,
}

/// Trabajo de la fuente antes de emitir: conversación importada, tramo en
/// revisión y borrador congelado. Solo vive en memoria.
#[derive(Default)]
pub(super) struct Drafting {
    pub(super) import: Option<ImportSession>,
    pub(super) range: Option<RangeReview>,
    pub(super) draft: Option<Vec<FrozenLine>>,
}
/// Lo que la interfaz tiene delante: pantalla y mensaje de estado.
pub(super) struct Display {
    pub(super) screen: Screen,
    pub(super) message: String,
}

/// Controlador sin ventana: recibe acciones y devuelve proyecciones.
pub struct Controller {
    pub(super) adapters: Adapters,
    pub(super) session: Session,
    pub(super) drafting: Drafting,
    pub(super) focus: Focus,
    pub(super) demo: Option<Demo>,
    pub(super) scan: Option<Scan>,
    pub(super) display: Display,
}
impl Controller {
    /// Controlador en la pantalla de inicio, sin ningún almacén abierto.
    pub fn new(adapters: Adapters) -> Self {
        Self {
            session: Session::new(adapters.clock.wall()),
            adapters,
            drafting: Drafting::default(),
            focus: Focus::default(),
            demo: None,
            scan: None,
            display: Display {
                screen: Screen::Home {},
                message: String::new(),
            },
        }
    }
    /// Proyección actual, tras comprobar la inactividad.
    pub fn view(&mut self) -> View {
        self.check_time();
        self.projection(None)
    }
    fn projection(&self, failure: Option<Failure>) -> View {
        let (error, error_code, help) = match failure {
            Some(failure) => (Some(failure.message), Some(failure.code), failure.help),
            None => (None, None, None),
        };
        View {
            mode: self.session.mode,
            locked: self.session.vault.is_none(),
            screen: self.display.screen.clone(),
            message: self.display.message.clone(),
            error,
            error_code,
            help,
            limits: Limits::CORE,
        }
    }
    /// Cierra el almacén abierto y descarta borradores y lecturas en curso.
    pub fn lock(&mut self) {
        // Se llama de forma redundante desde varios hilos y caminos: solo se
        // registra cuando de verdad se cierra un almacén abierto.
        if self.session.vault.is_some() {
            // El cierre del almacén lo anota `vault.close`; esto añade el contexto.
            tracing::debug!(
                target: LOG_TARGET,
                event_name = "vault.lock",
                mode = self.session.mode_token(),
                "Almacén bloqueado y borradores descartados"
            );
        }
        self.session.vault = None;
        self.drafting = Drafting::default();
        self.focus = Focus::default();
        self.demo = None;
        self.scan = None;
        self.display.screen = if self.session.mode.is_some() {
            Screen::Unlock {
                exists: self
                    .session
                    .mode
                    .is_some_and(|mode| self.adapters.gate.exists(mode.core())),
            }
        } else {
            Screen::Home {}
        };
        self.display.message = "Almacén bloqueado. Los borradores se han descartado".into();
    }
    /// Ejecuta una acción y devuelve la proyección resultante, con su error si lo hubo.
    pub fn dispatch(&mut self, action: Action, dialogs: &dyn Dialogs) -> View {
        // Una operación por acción, con un identificador aleatorio propio. El
        // sondeo va a nivel TRACE para no escribir una línea por segundo.
        let span = if action.is_unlogged() {
            tracing::Span::none()
        } else if action.is_polling() {
            tracing::trace_span!(
                target: LOG_TARGET,
                "operation",
                operation = action.name(),
                correlation_id = %uuid::Uuid::new_v4().simple(),
                outcome = tracing::field::Empty,
                error_code = tracing::field::Empty,
            )
        } else {
            tracing::info_span!(
                target: LOG_TARGET,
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
            self.touch();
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
    /// Sesión, almacén, importación y ejemplo: un método por acción. Las de
    /// intercambio siguen en `handle_exchange`.
    fn handle(&mut self, action: Action, dialogs: &dyn Dialogs) -> Result<(), Failure> {
        self.close_reader_before(&action)?;
        match action {
            Action::Status {} => Ok(()),
            Action::Interact {} => self.interact(),
            Action::Home {} => self.go_home(),
            Action::Lock {} => self.lock_store(),
            Action::SelectMode { mode } => self.select_mode(mode),
            Action::Unlock {
                phrase,
                confirmation,
            } => self.unlock(phrase, confirmation),
            Action::List { page } => self.list(page),
            Action::OpenCase { id } => self.open_case(id),
            Action::Delete { confirmed } => self.delete(confirmed),
            Action::Discard {} => self.discard(),
            Action::Import {} => self.import(dialogs),
            Action::ReviewPage { page, query } => self.review_page(page, &query),
            Action::MarkBarrier { record } => self.mark_barrier(record),
            Action::SetDateOrder { day_first } => self.set_date_order(day_first),
            Action::PrepareRange { start, end } => self.prepare_range(start, end),
            Action::AcceptRange {
                boundaries,
                participants,
                warnings,
            } => self.accept_range(boundaries, participants, warnings),
            Action::Panic { scope, confirmed } => self.panic(scope, confirmed),
            Action::SetDuress {
                current,
                phrase,
                confirmation,
            } => self.set_duress(current, phrase, confirmation),
            Action::ClearDuress {} => self.clear_duress(),
            Action::Demo {} => self.demo(),
            Action::DemoStep { approve } => self.demo_step(approve),
            Action::DemoCheck { different_receipt } => self.demo_check(different_receipt),
            Action::DemoRecipient {} => self.demo_recipient(),
            exchange => self.handle_exchange(exchange, dialogs),
        }
    }
    /// Consentimiento, entregas, peticiones y códigos: un método por acción.
    fn handle_exchange(&mut self, action: Action, dialogs: &dyn Dialogs) -> Result<(), Failure> {
        match action {
            Action::PreviewInitial { label, slots } => self.preview_initial(label, &slots),
            Action::Commit {
                preview_id,
                confirm_all,
                codes,
            } => self.commit(&preview_id, confirm_all, codes, dialogs),
            Action::Decide {
                preview_id,
                approve,
                confirm_all,
                codes,
            } => self.decide(&preview_id, approve, confirm_all, codes, dialogs),
            Action::ShareAgain {} => self.share_again(),
            Action::Retry { operation } => self.retry(operation),
            Action::ChooseExchange {} => self.choose_exchange(dialogs),
            Action::AcceptDelivery { preview_id } => self.accept_delivery(&preview_id),
            Action::Request { position, codes } => self.request(position, codes, dialogs),
            Action::Compare { id } => self.compare(&id),
            Action::CancelRequest { position } => self.cancel_request(position),
            Action::ReactivateRequest { position } => self.reactivate_request(position),
            Action::CodesDone {} => self.codes_done(),
            Action::ScanStart {} => self.scan_start(),
            Action::ScanFrame {
                width,
                height,
                luma,
            } => self.scan_frame(width, height, &luma),
            Action::ScanCancel {} => self.scan_cancel(),
            // Ya atendidas en `handle`. Se enumeran para que una acción nueva
            // no compile hasta tener su método.
            Action::Status {}
            | Action::Interact {}
            | Action::Home {}
            | Action::Lock {}
            | Action::SelectMode { .. }
            | Action::Unlock { .. }
            | Action::List { .. }
            | Action::OpenCase { .. }
            | Action::Delete { .. }
            | Action::Discard {}
            | Action::Import {}
            | Action::ReviewPage { .. }
            | Action::MarkBarrier { .. }
            | Action::SetDateOrder { .. }
            | Action::PrepareRange { .. }
            | Action::AcceptRange { .. }
            | Action::Panic { .. }
            | Action::SetDuress { .. }
            | Action::ClearDuress {}
            | Action::Demo {}
            | Action::DemoStep { .. }
            | Action::DemoCheck { .. }
            | Action::DemoRecipient {} => Ok(()),
        }
    }
}
