//! Sesión del adaptador: el estado que comparten los comandos de la vista
//! web, la vigilancia del sistema y la ventana. Es el controlador del núcleo
//! tras su candado, la marca de revocación pendiente y el permiso de cámara.
//! Aquí se decide cómo se ejecuta una acción y cuándo se aplica una
//! revocación respecto de la acción que tiene el controlador (decisiones
//! 0037, 0041 y 0043). No conoce la ventana ni la vista web: quien revoca le
//! dice cómo avisar, y los adaptadores reales los compone `setup`.
//!
//! El candado del controlador nunca se retiene mientras la persona contesta
//! a un diálogo nativo: la acción se parte en dos (`begin` y `resume`) y el
//! candado se suelta entre ambas. Así revocar la sesión con un diálogo
//! abierto cierra el almacén en el acto, y el candado solo puede encontrarse
//! ocupado lo que dura una acción sin nadie esperando. La revocación que lo
//! encuentra ocupado deja una marca, y la aplica esa acción antes de
//! soltarlo, vaya a terminar o a preguntar.
mod revoke;

pub(crate) use revoke::reason;
use revoke::{RevokeLock, SLEEP_POLL, lock_on_revoke, log_revoke};

use crate::LOG_TARGET;
use sealedlines_desktop::{
    Action, Asking, Controller, Dialogs, Rejection, Screen, Step, View, WatchFlag,
};
use std::{
    path::{Path, PathBuf},
    sync::{
        Mutex, MutexGuard, PoisonError, TryLockError,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

/// Estado que comparten los comandos, la vigilancia de sesión y la ventana.
pub(crate) struct Shared {
    controller: Mutex<Controller>,
    /// Turno de las acciones de la persona: van de una en una, también
    /// mientras una de ellas espera la respuesta a un diálogo con el
    /// controlador libre. No lo piden las acciones que protegen, ni revocar,
    /// ni el vigilante.
    turn: Mutex<()>,
    /// Revocación pendiente: llegó con el controlador tomado y la aplica el
    /// primero que lo tenga, sea la acción en curso, la siguiente o el
    /// vigilante.
    revoked: AtomicBool,
    /// Testigo que el núcleo consulta antes de abrir un almacén.
    watch: WatchFlag,
    /// El envenenamiento del controlador ya consta en el registro.
    poison_logged: AtomicBool,
    /// El núcleo tiene abierto el lector de códigos: única situación en la
    /// que la vista web puede recibir la cámara.
    reader_open: AtomicBool,
    /// Carpeta que propone el diálogo de guardar una salida.
    exports: Option<PathBuf>,
}

impl Shared {
    /// Estado inicial sobre un controlador ya compuesto, que consulta
    /// `watch`: almacén cerrado y sin vigilancia de sesión confirmada.
    /// `exports` es la carpeta de documentos del sistema, si la hay.
    pub(crate) fn over(controller: Controller, watch: WatchFlag, exports: Option<PathBuf>) -> Self {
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

    /// Carpeta que propone el diálogo de guardar una salida, si la hay.
    pub(crate) fn exports(&self) -> Option<&Path> {
        self.exports.as_deref()
    }

    /// Ejecuta una acción en el núcleo, preguntando con `dialogs` si hace
    /// falta. Una revocación pendiente se aplica antes y después de cada
    /// mitad, también cuando la primera termina en una pregunta: la vista
    /// que vuelve es la de después de aplicarla, y la cámara sigue a la
    /// pantalla que decide el núcleo, no a la interfaz. La que llegue tras
    /// la última mirada, con el controlador aún tomado, queda marcada para
    /// el siguiente que lo tome: una acción, o el vigilante en su vuelta.
    ///
    /// El candado del controlador se toma dos veces y se suelta mientras la
    /// persona contesta: en ese rato revocar, bloquear y borrar encuentran el
    /// controlador libre. Las demás acciones esperan su turno, como cuando el
    /// candado duraba toda la acción, y el núcleo descarta la respuesta si la
    /// sesión ya no es la que hizo la pregunta.
    pub(crate) fn run(&self, action: Action, dialogs: &dyn Dialogs) -> Result<View, Rejection> {
        let protective = action.is_protective();
        // El turno no protege ningún dato, solo el orden: envenenado sirve igual.
        let _turn = (!protective).then(|| self.turn.lock().unwrap_or_else(PoisonError::into_inner));
        let asking = {
            let mut controller = self.settled_controller(protective)?;
            let begun = controller.begin(action);
            match self.settle_step(&mut controller, begun) {
                Step::Done(view) => return Ok(*view),
                Step::Ask(asking) => asking,
            }
        };
        let chosen = self.ask(&asking, dialogs);
        let mut controller = self.settled_controller(false)?;
        let view = controller.resume(asking, chosen);
        Ok(self.settle(&mut controller, view))
    }

    /// El controlador para ejecutar una acción. Un candado envenenado por un
    /// fallo anterior cierra antes que nada el almacén que quedara abierto, y
    /// solo deja pasar las acciones que protegen (`protective`): bloquear,
    /// volver al inicio y el borrado de pánico no pueden depender de que lo
    /// anterior terminara bien. El resto se rechaza, porque el estado de una
    /// acción que falló a medias no se da por bueno.
    fn controller_for(&self, protective: bool) -> Result<MutexGuard<'_, Controller>, Rejection> {
        match self.controller.lock() {
            Ok(controller) => Ok(controller),
            Err(poisoned) => {
                let mut controller = poisoned.into_inner();
                // También retira la cámara: una acción rechazada aquí no llega
                // a publicar el permiso que corresponde a su vista.
                self.close_poisoned(&mut controller);
                if protective {
                    Ok(controller)
                } else {
                    Err(Rejection::ControllerPoisoned)
                }
            }
        }
    }

    /// El controlador con la revocación pendiente ya aplicada.
    fn settled_controller(
        &self,
        protective: bool,
    ) -> Result<MutexGuard<'_, Controller>, Rejection> {
        let mut controller = self.controller_for(protective)?;
        if self.revoked.swap(false, Ordering::SeqCst) {
            controller.lock();
        }
        Ok(controller)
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
        // La que se aplica aquí, dentro de `settle`, llegó cuando esa acción
        // ya la había mirado por última vez y nadie más la ha recogido: a lo
        // sumo un segundo tarde, que es lo que tarda el vigilante en volver.
        let view = controller.view();
        self.settle(&mut controller, view).locked
    }

    /// Aplica la revocación pendiente, si la hay: cierra el almacén y
    /// devuelve la vista que queda. Cerrar cambia la pantalla, no lo que le
    /// pasó a la acción: su fallo, con su código y su ayuda, sigue en la
    /// vista que vuelve. Un borrado de pánico que no se completó no puede
    /// contestarse como si nada porque la sesión se revocara a la vez
    /// (decisión 0043).
    fn apply_revocation(&self, controller: &mut Controller, view: View) -> View {
        if !self.revoked.swap(false, Ordering::SeqCst) {
            return view;
        }
        controller.lock();
        View {
            error: view.error,
            error_code: view.error_code,
            help: view.help,
            ..controller.view()
        }
    }

    /// Deja que la cámara siga a la pantalla de `view` y devuelve la vista
    /// que vale. La revocación pendiente se mira dos veces, antes y después
    /// de publicar el permiso, y quien revoca deja la marca antes de
    /// retirarlo ([`Shared::enforce_lock`]). Con ese orden:
    ///
    /// - la marca que ya estaba se aplica antes de publicar, y lo publicado
    ///   es que no hay cámara;
    /// - la que llega entre las dos miradas se ve en la segunda, que cierra
    ///   el almacén y retira el permiso;
    /// - la que llega después de la segunda queda para el siguiente que tome
    ///   el controlador, y su retirada del permiso es posterior a esta
    ///   publicación: es la que queda.
    ///
    /// En ningún caso sigue concedida la cámara cuando las dos, esta función
    /// y la revocación, han terminado.
    fn settle(&self, controller: &mut Controller, view: View) -> View {
        let view = self.apply_revocation(controller, view);
        self.publish(controller, view)
    }

    /// Publica el permiso de cámara que corresponde a `view` y vuelve a
    /// mirar la revocación: es la segunda mirada de [`Shared::settle`].
    fn publish(&self, controller: &mut Controller, view: View) -> View {
        self.reader_open.store(reader_open(&view), Ordering::SeqCst);
        let settled = self.apply_revocation(controller, view);
        if settled.locked {
            self.reader_open.store(false, Ordering::SeqCst);
        }
        settled
    }

    /// Lo que deja la primera mitad de una acción, con la sesión puesta al
    /// día antes de soltar el controlador. Las dos salidas pasan por
    /// [`Shared::settle`]: la que termina, con su vista; la que pregunta, con
    /// la vista del momento, porque el diálogo va a abrirse sobre ella. Si
    /// al ponerla al día el almacén queda cerrado (una revocación llegó
    /// mientras la acción tenía el controlador, o venció la inactividad), no
    /// se pregunta nada: la acción termina aquí con la respuesta que daría
    /// el núcleo a un diálogo contestado tras el cierre.
    fn settle_step(&self, controller: &mut Controller, step: Step) -> Step {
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

    /// Hace la pregunta de una acción y devuelve lo que la persona eligió,
    /// si el núcleo la sigue esperando y no ha llegado ninguna revocación.
    ///
    /// El diálogo se abre con el controlador suelto. Una revocación que
    /// llegue a partir de aquí lo encuentra libre, cierra el almacén en el
    /// acto, con el diálogo en pantalla, y el núcleo descarta lo que la
    /// persona elija. Lo que no ocurre es que se pregunte por una sesión que
    /// ya estaba cerrada, o a punto de cerrarse, la última vez que se miró.
    fn ask(&self, asking: &Asking, dialogs: &dyn Dialogs) -> Option<PathBuf> {
        let awaited = self.still_awaits(asking);
        self.ask_unless_revoked(awaited, asking, dialogs)
    }

    /// Vuelve a tomar el controlador un instante, aplica la revocación que
    /// hubiera pendiente y pregunta al núcleo si sigue esperando la
    /// respuesta de `asking`. No se guía por la marca: entre las dos mitades
    /// pudo recogerla el vigilante, o cerrar la sesión una acción que
    /// protege, y la marca ya no diría nada. Un controlador envenenado no
    /// espera nada.
    fn still_awaits(&self, asking: &Asking) -> bool {
        self.settled_controller(false)
            .is_ok_and(|controller| controller.awaits(asking))
    }

    /// Hace la pregunta si el núcleo la esperaba (`awaited`) y, ya con el
    /// controlador suelto, no hay ninguna revocación marcada. La marca que
    /// se ve aquí es la de una revocación que llegó mientras se miraba, con
    /// el controlador tomado: lo encontró ocupado y no pudo cerrar. Sin
    /// pregunta, la segunda mitad la aplica y responde «bloqueado», como si
    /// la persona hubiera cerrado el diálogo.
    fn ask_unless_revoked(
        &self,
        awaited: bool,
        asking: &Asking,
        dialogs: &dyn Dialogs,
    ) -> Option<PathBuf> {
        if !awaited || self.revoked.load(Ordering::SeqCst) {
            return None;
        }
        asking.put_to(dialogs)
    }

    /// Cierra lo que quedara abierto en un controlador cuyo candado envenenó
    /// un fallo anterior: el almacén, y con él el lector y la cámara. El
    /// fallo se anota una vez por proceso.
    fn close_poisoned(&self, controller: &mut Controller) {
        log_controller_poisoned(&self.poison_logged);
        controller.lock();
        self.reader_open.store(false, Ordering::SeqCst);
    }

    /// Revoca sin avisar ni registrar: retira la cámara y cierra el almacén.
    /// No espera: con una acción a medias deja la marca y responde `Busy`.
    pub(crate) fn enforce_lock(&self) -> RevokeLock {
        // La marca va antes que el permiso: [`Shared::settle`] publica el
        // permiso y después mira la marca, así que o la ve, o publicó antes
        // de que este permiso se retire.
        self.revoked.store(true, Ordering::SeqCst);
        self.reader_open.store(false, Ordering::SeqCst);
        // La marca se queda puesta aunque el almacén se cierre aquí mismo:
        // retirarla podría borrar la de otra revocación que llegue después y
        // encuentre el candado ocupado. Quien la recoja cerrará un almacén
        // ya cerrado, que no hace nada.
        lock_on_revoke(&self.controller, Controller::lock)
    }

    /// Como [`Shared::enforce_lock`], pero si una acción tiene tomado el
    /// controlador aguarda, `patience` como mucho, a que lo suelte y el
    /// almacén quede cerrado. Responde `Busy` solo si se agota el plazo.
    fn enforce_lock_within(&self, patience: Duration) -> RevokeLock {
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

    /// Revoca, lo anota y después avisa con `announce`, que es como quien
    /// tiene la ventana le dice a la interfaz que vacíe la pantalla.
    pub(crate) fn revoke(&self, reason: &'static str, announce: impl FnOnce()) {
        self.revoke_unannounced(reason);
        announce();
    }
}

/// El candado envenenado no se recupera y la interfaz sondea cada segundo: el
/// error se anota una vez por proceso, aunque cada llamada que no sea de
/// protección siga rechazándose.
fn log_controller_poisoned(logged: &AtomicBool) {
    if !logged.swap(true, Ordering::SeqCst) {
        tracing::error!(target: LOG_TARGET, event_name = "ipc.controller_poisoned",
            "Controlador inutilizable tras un fallo anterior"
        );
    }
}

/// El lector de códigos está en pantalla y el almacén sigue abierto.
fn reader_open(view: &View) -> bool {
    !view.locked && matches!(view.screen, Screen::Scan { .. })
}

#[cfg(test)]
pub(crate) mod tests;
