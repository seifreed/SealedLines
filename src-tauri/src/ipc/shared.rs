//! Estado que comparten los comandos, la vigilancia de sesión y la ventana:
//! el controlador del núcleo tras su candado, la marca de revocación
//! pendiente y el permiso de cámara. Aquí se decide cuándo se aplica una
//! revocación respecto de la acción que tiene el controlador (decisiones
//! 0037 y 0041).
use super::notify;
use super::revoke::{RevokeLock, SLEEP_POLL, lock_on_revoke, log_revoke, reason};
use crate::LOG_TARGET;
use sealedlines_desktop::{
    Adapters, Asking, Controller, Dialogs, Screen, Step, UiEvent, View, WatchFlag,
};
use sealedlines_qr::QrCodes;
use sealedlines_store::{DiskFiles, SystemClock, SystemEntropy, VaultGate};
use std::{
    path::PathBuf,
    sync::{
        Mutex, TryLockError,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

/// Controlador del núcleo sobre los adaptadores reales: almacenes cifrados
/// bajo `root`, archivos en disco, reloj y azar del sistema, códigos QR y el
/// testigo `watch` de la vigilancia de sesión.
fn controller(root: PathBuf, watch: WatchFlag) -> Controller {
    Controller::new(Adapters {
        vaults: Box::new(VaultGate::new(root)),
        watch: Box::new(watch),
        files: Box::new(DiskFiles),
        clock: Box::new(SystemClock),
        entropy: Box::new(SystemEntropy),
        codes: Box::new(QrCodes),
    })
}

/// Estado que comparten los comandos, la vigilancia de sesión y la ventana.
pub(crate) struct Shared {
    pub(super) controller: Mutex<Controller>,
    /// Turno de las acciones de la persona: van de una en una, también
    /// mientras una de ellas espera la respuesta a un diálogo con el
    /// controlador libre. No lo piden las acciones que protegen, ni revocar,
    /// ni el vigilante.
    pub(super) turn: Mutex<()>,
    pub(super) revoked: AtomicBool,
    /// Testigo que el núcleo consulta antes de abrir un almacén.
    watch: WatchFlag,
    /// El envenenamiento del controlador ya consta en el registro.
    pub(super) poison_logged: AtomicBool,
    /// El núcleo tiene abierto el lector de códigos: única situación en la
    /// que la vista web puede recibir la cámara.
    pub(super) reader_open: AtomicBool,
    /// Carpeta que propone el diálogo de guardar una salida.
    pub(super) exports: Option<PathBuf>,
}

impl Shared {
    /// Estado inicial: almacén cerrado y sin vigilancia de sesión confirmada.
    /// `exports` es la carpeta de documentos del sistema, si la hay.
    pub(crate) fn new(root: PathBuf, exports: Option<PathBuf>) -> Self {
        let watch = WatchFlag::default();
        Self::over(controller(root, watch.clone()), watch, exports)
    }

    /// Estado inicial sobre un controlador ya compuesto, que consulta `watch`.
    pub(super) fn over(controller: Controller, watch: WatchFlag, exports: Option<PathBuf>) -> Self {
        Self {
            controller: Mutex::new(controller),
            turn: Mutex::new(()),
            revoked: AtomicBool::new(false),
            watch,
            poison_logged: AtomicBool::new(false),
            reader_open: AtomicBool::new(false),
            exports,
        }
    }

    /// Anota si hay vigilancia de bloqueo del sistema. Sin ella el núcleo
    /// no abre ningún almacén: la regla es suya, aquí solo se le informa.
    pub(crate) fn set_monitor_ready(&self, ready: bool) {
        self.watch.set(ready);
    }

    /// La vigilancia de bloqueo del sistema consta como activa.
    #[cfg(test)]
    pub(crate) fn monitor_is_ready(&self) -> bool {
        self.watch.is_set()
    }

    /// El núcleo tiene abierto el lector de códigos con el almacén desbloqueado.
    pub(crate) fn reader_is_open(&self) -> bool {
        self.reader_open.load(Ordering::SeqCst)
    }

    /// Pone al día la sesión sin que la interfaz lo pida: se aplica una
    /// revocación pendiente, el núcleo aplica el bloqueo por inactividad si
    /// toca y la cámara sigue a la pantalla que queda. Dice si el almacén
    /// está cerrado; con una acción a medias no toca nada y responde que
    /// no, porque ella dejará el estado. Un diálogo abierto no cuenta: el
    /// controlador está libre mientras la persona contesta, y la inactividad
    /// se aplica igual. Un controlador envenenado cuenta como bloqueado: se
    /// cierra lo que tuviera abierto y se retira la cámara.
    pub(crate) fn settle_when_free(&self) -> bool {
        let mut controller = match self.controller.try_lock() {
            Ok(controller) => controller,
            Err(TryLockError::Poisoned(poisoned)) => {
                self.close_poisoned(&mut poisoned.into_inner());
                return true;
            }
            Err(TryLockError::WouldBlock) => return false,
        };
        // La acción que tiene el candado aplica la marca antes de soltarlo.
        // Aquí se aplica la que llegó cuando esa acción ya la había mirado
        // por última vez y nadie más la ha recogido: a lo sumo un segundo
        // tarde, que es lo que tarda el vigilante en volver.
        if self.revoked.swap(false, Ordering::SeqCst) {
            controller.lock();
        }
        let view = controller.view();
        self.settle(&mut controller, view).locked
    }

    /// Deja que la cámara siga a la pantalla de `view` y devuelve la vista
    /// que vale. El permiso se publica antes de mirar si hay una revocación
    /// pendiente: una que llegue en cualquier momento, o bien encuentra el
    /// permiso ya publicado y lo retira ella, o bien deja la marca a tiempo
    /// de que se vea aquí, se cierre el almacén y se retire el permiso. En
    /// ningún orden queda la cámara concedida con la sesión revocada.
    pub(super) fn settle(&self, controller: &mut Controller, view: View) -> View {
        self.reader_open.store(reader_open(&view), Ordering::SeqCst);
        if self.revoked.swap(false, Ordering::SeqCst) {
            controller.lock();
            self.reader_open.store(false, Ordering::SeqCst);
            return controller.view();
        }
        view
    }

    /// Lo que deja la primera mitad de una acción, con la sesión puesta al
    /// día antes de soltar el controlador. Las dos salidas pasan por
    /// [`Shared::settle`]: la que termina, con su vista; la que pregunta, con
    /// la vista del momento, porque el diálogo va a abrirse sobre ella. Si
    /// al ponerla al día el almacén queda cerrado (una revocación llegó
    /// mientras la acción tenía el controlador, o venció la inactividad), no
    /// se pregunta nada: la acción termina aquí con la respuesta que daría
    /// el núcleo a un diálogo contestado tras el cierre.
    pub(super) fn settle_step(&self, controller: &mut Controller, step: Step) -> Step {
        let view = match step {
            Step::Done(view) => self.settle(controller, *view),
            Step::Ask(asking) => {
                let current = controller.view();
                if !self.settle(controller, current).locked {
                    return Step::Ask(asking);
                }
                let refused = controller.resume(asking, None);
                self.settle(controller, refused)
            }
        };
        Step::Done(Box::new(view))
    }

    /// Hace la pregunta de una acción, ya con el controlador suelto, y
    /// devuelve lo que la persona eligió. No pregunta si hay una revocación
    /// pendiente: es la que llegó después de la última mirada de la primera
    /// mitad y todavía encontró el candado ocupado. La segunda mitad la
    /// aplica y responde «bloqueado», como si la persona hubiera cerrado el
    /// diálogo. Cualquier revocación posterior encuentra el candado libre y
    /// cierra el almacén ella misma, con el diálogo abierto.
    pub(super) fn ask(&self, asking: &Asking, dialogs: &dyn Dialogs) -> Option<PathBuf> {
        if self.revoked.load(Ordering::SeqCst) {
            return None;
        }
        asking.put_to(dialogs)
    }

    /// Cierra lo que quedara abierto en un controlador cuyo candado envenenó
    /// un fallo anterior: el almacén, y con él el lector y la cámara. El
    /// fallo se anota una vez por proceso.
    pub(super) fn close_poisoned(&self, controller: &mut Controller) {
        log_controller_poisoned(&self.poison_logged);
        controller.lock();
        self.reader_open.store(false, Ordering::SeqCst);
    }

    /// Revoca sin avisar ni registrar: retira la cámara y cierra el almacén.
    /// No espera: con una acción a medias deja la marca y responde `Busy`.
    pub(crate) fn enforce_lock(&self) -> RevokeLock {
        // La marca va antes que el permiso: así `settle`, que publica el
        // permiso y después mira la marca, nunca la pasa por alto.
        self.revoked.store(true, Ordering::SeqCst);
        self.reader_open.store(false, Ordering::SeqCst);
        lock_on_revoke(&self.controller, Controller::lock)
    }

    /// Como [`Shared::enforce_lock`], pero si una acción tiene tomado el
    /// controlador aguarda, `patience` como mucho, a que lo suelte y el
    /// almacén quede cerrado. Responde `Busy` solo si se agota el plazo.
    pub(super) fn enforce_lock_within(&self, patience: Duration) -> RevokeLock {
        let outcome = self.enforce_lock();
        if outcome != RevokeLock::Busy {
            return outcome;
        }
        let deadline = Instant::now() + patience;
        while Instant::now() < deadline {
            std::thread::sleep(SLEEP_POLL.min(patience));
            if self.settle_when_free() {
                return RevokeLock::Locked;
            }
        }
        RevokeLock::Busy
    }

    /// Revoca y lo anota, sin avisar a la interfaz. Si el sistema espera a
    /// la aplicación para suspender o cerrar la sesión, aguarda a que una
    /// acción en curso termine, con el plazo de esta plataforma
    /// ([`reason::patience`]): quien llama puede dar por cerrado el almacén
    /// salvo que el registro diga `session.revoke_pending`.
    pub(crate) fn revoke_unannounced(&self, reason: &'static str) -> RevokeLock {
        let outcome = match reason::patience(reason, reason::HOST) {
            Some(patience) => self.enforce_lock_within(patience),
            None => self.enforce_lock(),
        };
        log_revoke(reason, outcome);
        outcome
    }

    pub(crate) fn revoke(&self, app: &tauri::AppHandle, reason: &'static str) {
        self.revoke_unannounced(reason);
        notify(app, UiEvent::PrivacyLock.name());
    }
}

/// El candado envenenado no se recupera y la interfaz sondea cada segundo: el
/// error se anota una vez por proceso, aunque cada llamada que no sea de
/// protección siga rechazándose.
pub(super) fn log_controller_poisoned(logged: &AtomicBool) {
    if !logged.swap(true, Ordering::SeqCst) {
        tracing::error!(target: LOG_TARGET, event_name = "ipc.controller_poisoned",
            "Controlador inutilizable tras un fallo anterior"
        );
    }
}

/// El lector de códigos está en pantalla y el almacén sigue abierto.
pub(super) fn reader_open(view: &View) -> bool {
    !view.locked && matches!(view.screen, Screen::Scan { .. })
}
