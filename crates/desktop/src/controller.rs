//! Estado de la ventana, despacho de acciones y proyección hacia la interfaz.
use super::{
    LOG_TARGET,
    action::{Action, payload::DialogLabel},
    failure::Failure,
    ids,
    session::{Focus, Session},
    view::{Limits, Notice, Screen, View},
};
use sealedlines_app::{
    codes::Scan,
    demo::Demo,
    drafting::Drafting,
    policy::Activity,
    ports::{Clock, Codes, ExchangeFiles, SessionWatch, Vaults},
    session::store_exists,
};
use sealedlines_protocol::Entropy;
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
    /// Pide elegir un archivo existente de la clase dada. `filter` es el
    /// nombre que la interfaz da al filtro, en su idioma.
    fn open(&self, kind: FileKind, filter: &DialogLabel) -> Option<PathBuf>;
    /// Pide dónde guardar una salida, con `name` como nombre propuesto.
    fn save(&self, name: &str) -> Option<PathBuf>;
}

/// Adaptadores del sistema que el controlador recibe ya construidos: los
/// compone quien arranca la aplicación.
pub struct Adapters {
    /// Almacenes: su puerta, sus registros de guarda y su constancia.
    pub vaults: Box<dyn Vaults + Send>,
    /// Vigilancia de sesión del sistema.
    pub watch: Box<dyn SessionWatch + Send>,
    /// Archivos que la persona elige.
    pub files: Box<dyn ExchangeFiles + Send>,
    /// Reloj del equipo.
    pub clock: Box<dyn Clock + Send>,
    /// Fuente de azar del sistema.
    pub entropy: Box<dyn Entropy + Send>,
    /// Dibujo y lectura de códigos.
    pub codes: Box<dyn Codes + Send>,
}

/// Lo que la interfaz tiene delante: pantalla y aviso de estado.
pub(super) struct Display {
    /// Pantalla actual.
    pub(super) screen: Screen,
    /// Aviso de estado vigente.
    pub(super) notice: Option<Notice>,
}

/// Lector de códigos abierto: la lectura en curso y la pantalla que tapa,
/// sea la que sea. Ni abrirlo ni cerrarlo leen el almacén, así que ninguna
/// acción, y menos las que bloquean o borran, depende de que el almacén
/// responda para salir del lector.
pub(super) struct Reader {
    /// Tramas recibidas hasta ahora.
    pub(super) scan: Scan,
    /// Pantalla que había al abrir el lector. Mientras está abierto nada
    /// cambia en el almacén ni en la memoria: al cerrarlo sigue siendo la
    /// vigente, con la vista de consentimiento que tuviera a la espera.
    pub(super) behind: Screen,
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
    /// Lector de códigos abierto. Lo está si, y solo si, la pantalla es la
    /// del lector.
    pub(super) scan: Option<Reader>,
    /// Lo que la interfaz tiene delante.
    pub(super) display: Display,
}
impl Controller {
    /// Controlador en la pantalla de inicio, sin ningún almacén abierto.
    pub fn new(adapters: Adapters) -> Self {
        Self {
            session: Session::new(Activity::starting(&*adapters.clock)),
            adapters,
            drafting: Drafting::default(),
            focus: Focus::default(),
            demo: None,
            scan: None,
            display: Display {
                screen: Screen::Home {},
                notice: None,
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
            Some(failure) => (Some(failure.refusal), Some(failure.code), failure.help),
            None => (None, None, None),
        };
        View {
            mode: self.session.mode,
            locked: self.session.vault.is_none(),
            screen: self.display.screen.clone(),
            notice: self.display.notice,
            error,
            error_code,
            help,
            limits: Limits::CORE,
        }
    }
    /// Revoca la sesión desde fuera: inactividad, suspensión, pérdida de la
    /// vigilancia o cierre de la ventana. Cierra el almacén abierto, descarta
    /// lo que dependía de él y lo avisa.
    ///
    /// Se llama de forma redundante desde varios hilos y caminos, y sin
    /// almacén abierto no hace nada: no hay nada que revocar, el aviso del
    /// cierre anterior sigue en pantalla y el ejemplo ficticio, que no usa
    /// ningún almacén, no se interrumpe.
    pub fn lock(&mut self) {
        if self.session.vault.is_some() {
            self.close_everything();
            self.display.notice = Some(Notice::Locked);
        }
    }
    /// Una acción de la persona que cierra lo abierto (bloquear, volver al
    /// inicio, cambiar de modo, abrir el ejemplo o borrar). Como toda acción
    /// sustituye el aviso anterior, y solo anuncia un bloqueo si de verdad
    /// cerró un almacén.
    pub(super) fn start_over(&mut self) {
        let was_open = self.close_everything();
        self.display.notice = was_open.then_some(Notice::Locked);
    }
    /// Cierra el almacén abierto, descarta borradores, expediente, ejemplo y
    /// lector, y deja la pantalla de bloqueo del modo o la de inicio. Nada de
    /// esto puede fallar. Dice si había un almacén abierto.
    fn close_everything(&mut self) -> bool {
        let was_open = self.session.vault.is_some();
        if was_open {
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
        self.display.screen = match self.session.mode {
            Some(mode) => Screen::Unlock {
                exists: store_exists(&*self.adapters.vaults, mode.core()),
            },
            None => Screen::Home {},
        };
        was_open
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
                correlation_id = %ids::correlation_id(),
                outcome = tracing::field::Empty,
                error_code = tracing::field::Empty,
            )
        } else {
            tracing::info_span!(
                target: LOG_TARGET,
                "operation",
                operation = action.name(),
                correlation_id = %ids::correlation_id(),
                outcome = tracing::field::Empty,
                error_code = tracing::field::Empty,
            )
        };
        let _operation = span.enter();
        self.check_time();
        // Ni el sondeo ni las imágenes de la cámara cuentan como actividad de
        // la persona: no aplazan el bloqueo por inactividad.
        if !matches!(action, Action::Status {} | Action::ScanFrame(_)) {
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
}
