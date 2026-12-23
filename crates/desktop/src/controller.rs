//! Estado de la ventana, despacho de acciones y proyección hacia la interfaz.
use super::{
    LOG_TARGET,
    action::Action,
    failure::Failure,
    handlers::codes::Scan,
    routing::Routed,
    session::{Focus, Session},
    view::{Limits, Screen, View},
};
use sealedlines_app::{
    demo::Demo,
    ports::{Clock, ExchangeFiles, StoreGate},
    session::store_exists,
};
use sealedlines_protocol::{
    FrozenLine,
    transcript::{ImportSession, RangeReview},
};
use std::path::PathBuf;

/// Qué clase de archivo se pide a la persona que elija.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileKind {
    /// Conversación exportada: `.txt` de WhatsApp o `.json` de Telegram.
    Transcript,
    /// Archivo de intercambio `.slines`.
    Exchange,
}

/// Diálogos nativos de archivo, que solo puede abrir quien tiene la ventana.
/// El controlador no ve el sistema de archivos: recibe la ruta que la
/// persona eligió, o `None` si canceló.
pub trait Dialogs {
    /// Pide elegir un archivo existente de la clase dada.
    fn open(&self, kind: FileKind) -> Option<PathBuf>;
    /// Pide dónde guardar una salida, con `name` como nombre propuesto.
    fn save(&self, name: &str) -> Option<PathBuf>;
}

/// Adaptadores del sistema que el controlador recibe ya construidos: los
/// compone quien arranca la aplicación.
pub struct Adapters {
    /// Puerta de los almacenes.
    pub gate: Box<dyn StoreGate + Send>,
    /// Archivos que la persona elige.
    pub files: Box<dyn ExchangeFiles + Send>,
    /// Reloj del equipo.
    pub clock: Box<dyn Clock + Send>,
}

/// Trabajo de la fuente antes de emitir: conversación importada, tramo en
/// revisión y borrador congelado. Solo vive en memoria.
#[derive(Default)]
pub(super) struct Drafting {
    /// Conversación importada.
    pub(super) import: Option<ImportSession>,
    /// Tramo en revisión.
    pub(super) range: Option<RangeReview>,
    /// Tramo aceptado, sin nombres.
    pub(super) draft: Option<Vec<FrozenLine>>,
}
/// Lo que la interfaz tiene delante: pantalla y mensaje de estado.
pub(super) struct Display {
    /// Pantalla actual.
    pub(super) screen: Screen,
    /// Mensaje de estado.
    pub(super) message: String,
}

/// Controlador sin ventana: recibe acciones y devuelve proyecciones.
pub struct Controller {
    /// Adaptadores del sistema.
    pub(super) adapters: Adapters,
    /// Modo, almacén abierto e inactividad.
    pub(super) session: Session,
    /// Trabajo de la fuente antes de emitir.
    pub(super) drafting: Drafting,
    /// Expediente abierto y vista de consentimiento.
    pub(super) focus: Focus,
    /// Ejemplo ficticio en curso.
    pub(super) demo: Option<Demo>,
    /// Lectura con cámara en curso.
    pub(super) scan: Option<Scan>,
    /// Lo que la interfaz tiene delante.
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
    /// Proyección del estado actual, con el fallo de la acción si lo hubo.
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
                    .is_some_and(|mode| store_exists(&*self.adapters.gate, mode.core())),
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
    /// Asigna la acción a su familia; cada familia tiene un método por acción.
    fn handle(&mut self, action: Action, dialogs: &dyn Dialogs) -> Result<(), Failure> {
        self.close_reader_before(&action)?;
        match Routed::try_from(action)? {
            Routed::Session(action) => self.handle_session(action),
            Routed::Case(action) => self.handle_case(action),
            Routed::Import(action) => self.handle_import(action, dialogs),
            Routed::Exchange(action) => self.handle_exchange(action, dialogs),
            Routed::Codes(action) => self.handle_codes(action),
            Routed::Demo(action) => self.handle_demo(action),
        }
    }
}
