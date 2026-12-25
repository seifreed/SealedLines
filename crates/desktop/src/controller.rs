//! Estado de la ventana, despacho de acciones y proyección hacia la interfaz.
use super::{
    LOG_TARGET,
    action::{Action, DesktopMode},
    failure::Failure,
    handlers::Unwiped,
    ids,
    question::{Asking, Dialogs, Progress, Questions, Step},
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

/// Operación del diagnóstico de `$action`, al nivel `$level`: los mismos
/// campos a cualquier nivel.
macro_rules! operation_span {
    ($level:expr, $action:expr) => {
        tracing::span!(
            target: LOG_TARGET,
            $level,
            "operation",
            operation = $action.name(),
            correlation_id = %ids::correlation_id(),
            outcome = tracing::field::Empty,
            error_code = tracing::field::Empty,
        )
    };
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
/// sea la que sea. Cerrarlo no lee el almacén, así que ninguna acción, y
/// menos las que bloquean o borran, depende de que el almacén responda para
/// salir del lector. Abrirlo sí lo lee, para comprobar que el expediente
/// abierto admite intercambios, y no cambia nada si esa lectura falla.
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
    /// Pregunta a la persona que espera respuesta.
    pub(super) questions: Questions,
    /// Lo que un borrado de pánico dejó sin destruir. No es parte de lo que
    /// hay en pantalla: no lo retira ninguna acción ni ningún cierre.
    pub(super) unwiped: Option<Unwiped>,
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
            questions: Questions::default(),
            unwiped: None,
        }
    }
    /// Proyección actual, tras comprobar la inactividad.
    pub fn view(&mut self) -> View {
        self.check_time();
        self.projection(None)
    }
    /// Proyección del estado actual, con el fallo de la acción si lo hubo.
    /// Un borrado de pánico sin completar se dice antes que cualquier otro
    /// aviso: es lo único que la persona no puede dejar de saber.
    fn projection(&self, failure: Option<Failure>) -> View {
        let (error, error_code, help) = match failure {
            Some(failure) => (Some(failure.refusal), Some(failure.code), failure.help),
            None => (None, None, None),
        };
        View {
            mode: self.session.mode,
            locked: self.session.vault.is_none(),
            screen: self.display.screen.clone(),
            notice: self
                .unwiped
                .map(|_| Notice::WipeUnfinished)
                .or(self.display.notice),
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
            self.close_everything(self.session.mode);
            self.display.notice = Some(Notice::Locked);
        }
    }
    /// Una acción de la persona que cierra lo abierto (bloquear, volver al
    /// inicio, cambiar de modo, abrir el ejemplo o borrar) y deja la sesión
    /// en `mode`. Como toda acción sustituye el aviso anterior, y solo
    /// anuncia un bloqueo si de verdad cerró un almacén.
    pub(super) fn start_over(&mut self, mode: Option<DesktopMode>) {
        let was_open = self.close_everything(mode);
        self.display.notice = was_open.then_some(Notice::Locked);
    }
    /// Cierra el almacén abierto, descarta borradores, expediente, ejemplo,
    /// lector y la pregunta que esperase respuesta, y deja la sesión en
    /// `mode` con su pantalla de bloqueo, o en la de inicio si no hay modo.
    /// El modo se fija antes de calcular la pantalla: las dos cosas no
    /// pueden quedar desparejadas. Nada de esto puede fallar. Dice si había
    /// un almacén abierto.
    fn close_everything(&mut self, mode: Option<DesktopMode>) -> bool {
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
        self.session.mode = mode;
        self.drafting = Drafting::default();
        self.focus = Focus::default();
        self.demo = None;
        self.scan = None;
        self.questions.withdraw();
        self.display.screen = match mode {
            Some(mode) => Screen::Unlock {
                exists: store_exists(&*self.adapters.vaults, mode.core()),
            },
            None => Screen::Home {},
        };
        was_open
    }
    /// Ejecuta una acción de principio a fin, preguntando con `dialogs` si
    /// hace falta, y devuelve la proyección resultante, con su error si lo
    /// hubo. El controlador queda tomado mientras la persona contesta: vale
    /// para quien lo usa desde un solo hilo. Quien lo comparte usa
    /// [`Controller::begin`] y [`Controller::resume`] y lo suelta entre las
    /// dos.
    pub fn dispatch(&mut self, action: Action, dialogs: &dyn Dialogs) -> View {
        match self.begin(action) {
            Step::Done(view) => *view,
            Step::Ask(asking) => {
                let chosen = asking.put_to(dialogs);
                self.resume(asking, chosen)
            }
        }
    }
    /// Empieza una acción. Termina con su proyección o con una pregunta para
    /// la persona; en ese caso lo que la acción dejó a medias se queda aquí
    /// hasta [`Controller::resume`], y cerrar la sesión lo descarta.
    pub fn begin(&mut self, action: Action) -> Step {
        // Una operación por acción, con un identificador aleatorio propio. El
        // sondeo va a nivel TRACE para no escribir una línea por segundo.
        let span = if action.is_unlogged() {
            tracing::Span::none()
        } else if action.is_polling() {
            operation_span!(tracing::Level::TRACE, action)
        } else {
            operation_span!(tracing::Level::INFO, action)
        };
        match span.in_scope(|| self.start(action)) {
            Ok(Progress::Ask(question, paused)) => Step::Ask(Asking {
                serial: self.questions.open(paused),
                question,
                span,
            }),
            Ok(Progress::Done) => Step::Done(Box::new(self.projection(None))),
            Err(failure) => Step::Done(Box::new(self.refused(&span, failure))),
        }
    }
    /// Sigue la acción que abrió `asking` con lo que la persona eligió, o
    /// `None` si cerró el diálogo. Mientras elegía la sesión pudo revocarse
    /// o caducar: entonces lo que la acción dejó a medias ya no existe, la
    /// elección se descarta y la respuesta es que el almacén está bloqueado.
    pub fn resume(&mut self, asking: Asking, chosen: Option<PathBuf>) -> View {
        let Asking { serial, span, .. } = asking;
        match span.in_scope(|| self.answer(serial, chosen)) {
            Ok(()) => self.projection(None),
            Err(failure) => self.refused(&span, failure),
        }
    }
    /// La pregunta de `asking` sigue esperando respuesta: ni se cerró la
    /// sesión ni otra acción la retiró. Quien comparte el controlador lo
    /// consulta, con él tomado, justo antes de abrir el diálogo: si ya no se
    /// espera, [`Controller::resume`] descartaría lo que la persona eligiera
    /// y no hay por qué preguntarle.
    pub fn awaits(&self, asking: &Asking) -> bool {
        self.session.vault.is_some() && self.questions.awaits(asking.serial)
    }
    /// Comprueba la inactividad, anota la actividad de la persona y atiende
    /// la acción.
    fn start(&mut self, action: Action) -> Result<Progress, Failure> {
        self.check_time();
        // Ni el sondeo ni las imágenes de la cámara cuentan como actividad de
        // la persona: no aplazan el bloqueo por inactividad.
        if !matches!(action, Action::Status {} | Action::ScanFrame(_)) {
            self.touch();
        }
        // Una acción de la persona deja sin efecto la pregunta que siguiera
        // abierta: su respuesta no puede aplicarse a un estado que ya es
        // otro. El adaptador solo deja pasar aquí las que protegen.
        if !action.is_polling() {
            self.questions.withdraw();
        }
        self.handle(action)
    }
    /// La proyección de una acción rechazada, con el fallo anotado en su
    /// operación.
    fn refused(&self, span: &tracing::Span, failure: Failure) -> View {
        span.record("outcome", "error");
        span.record("error_code", failure.code);
        self.projection(Some(failure))
    }
}
