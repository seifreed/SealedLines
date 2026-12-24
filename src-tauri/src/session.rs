//! Sesión del adaptador: el estado que comparten los comandos de la vista
//! web, la vigilancia del sistema y la ventana. Es el controlador del núcleo
//! tras su candado, la cuenta de revocaciones y el permiso de cámara.
//! Aquí se decide cómo se ejecuta una acción y cuándo se aplica una
//! revocación respecto de quien tiene el controlador (decisiones 0037, 0041,
//! 0043 y 0045). No conoce la ventana ni la vista web: quien revoca le dice
//! cómo avisar, y los adaptadores reales los compone `setup`.
//!
//! El candado del controlador nunca se retiene mientras la persona contesta
//! a un diálogo nativo: la acción se parte en dos (`begin` y `resume`) y el
//! candado se suelta entre ambas. Así revocar la sesión con un diálogo
//! abierto cierra el almacén en el acto, y el candado solo puede encontrarse
//! ocupado lo que dura una acción sin nadie esperando.
//!
//! Una revocación no se pierde ni queda pendiente de que alguien pase
//! ([`hold`]): la que encuentra el controlador libre cierra ella, y la que
//! lo encuentra tomado la aplica quien lo tiene antes de soltarlo, porque
//! no puede soltarlo de otro modo. Además, una acción que entró antes de
//! una revocación termina con el almacén cerrado aunque le llegara el turno
//! después: tampoco lo abre una orden que estaba en cola.
mod hold;
#[cfg(test)]
mod probe;
mod revoke;

pub(crate) use revoke::reason;
use revoke::{RevokeLock, SLEEP_POLL, lock_on_revoke, log_revoke};

use crate::LOG_TARGET;
use hold::{Gate, Hold};
#[cfg(test)]
use probe::{Point, Probe};
use sealedlines_desktop::{Action, Asking, Controller, Dialogs, Rejection, Step, View, WatchFlag};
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
    /// La puerta: cuántas revocaciones han llegado y el permiso de cámara.
    /// Se toma un instante, nunca durante un trabajo, y siempre después del
    /// controlador si se tienen los dos ([`hold`]).
    gate: Mutex<Gate>,
    /// Testigo que el núcleo consulta antes de abrir un almacén.
    watch: WatchFlag,
    /// El envenenamiento del controlador ya consta en el registro.
    poison_logged: AtomicBool,
    /// Carpeta que propone el diálogo de guardar una salida.
    exports: Option<PathBuf>,
    /// Lo que una prueba intercala en los puntos de pausa del protocolo.
    #[cfg(test)]
    probe: Probe,
}

impl Shared {
    /// Estado inicial sobre un controlador ya compuesto, que consulta
    /// `watch`: almacén cerrado y sin vigilancia de sesión confirmada.
    /// `exports` es la carpeta de documentos del sistema, si la hay.
    pub(crate) fn over(controller: Controller, watch: WatchFlag, exports: Option<PathBuf>) -> Self {
        Self {
            controller: Mutex::new(controller),
            turn: Mutex::new(()),
            gate: Mutex::default(),
            watch,
            poison_logged: AtomicBool::new(false),
            exports,
            #[cfg(test)]
            probe: Probe::default(),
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
        self.gate().reader_is_open()
    }

    /// Carpeta que propone el diálogo de guardar una salida, si la hay.
    pub(crate) fn exports(&self) -> Option<&Path> {
        self.exports.as_deref()
    }

    /// La puerta, tomada. Lo que guarda vale aunque un fallo la envenenara:
    /// son una cuenta y un permiso, que ninguna operación deja a medias.
    fn gate(&self) -> MutexGuard<'_, Gate> {
        self.gate.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Cuántas revocaciones han llegado hasta ahora.
    fn revocations(&self) -> u64 {
        self.gate().revocations()
    }

    /// Ejecuta una acción en el núcleo, preguntando con `dialogs` si hace
    /// falta. Lo primero que hace es contar las revocaciones: cualquiera que
    /// llegue después, en el punto que sea, deja el almacén cerrado cuando
    /// la acción suelta el controlador, y la vista que vuelve es la de
    /// después de cerrarlo. La cámara sigue a la pantalla que decide el
    /// núcleo, no a la interfaz.
    ///
    /// El candado del controlador se toma dos veces y se suelta mientras la
    /// persona contesta: en ese rato revocar, bloquear y borrar encuentran el
    /// controlador libre. Las demás acciones esperan su turno, como cuando el
    /// candado duraba toda la acción, y el núcleo descarta la respuesta si la
    /// sesión ya no es la que hizo la pregunta.
    pub(crate) fn run(&self, action: Action, dialogs: &dyn Dialogs) -> Result<View, Rejection> {
        let protective = action.is_protective();
        let entered = self.revocations();
        #[cfg(test)]
        self.reached(Point::Entered);
        // El turno no protege ningún dato, solo el orden: envenenado sirve igual.
        let _turn = (!protective).then(|| self.turn.lock().unwrap_or_else(PoisonError::into_inner));
        let asking = {
            let mut hold = self.hold(entered, protective)?;
            #[cfg(test)]
            self.reached(Point::Taken);
            let begun = hold.controller().begin(action);
            #[cfg(test)]
            self.reached(Point::Begun);
            match begun {
                Step::Done(view) => return Ok(hold.release(*view)),
                Step::Ask(asking) => {
                    hold.release_to_ask();
                    asking
                }
            }
        };
        #[cfg(test)]
        self.reached(Point::Released);
        let chosen = self.ask(&asking, entered, dialogs);
        #[cfg(test)]
        self.reached(Point::Answered);
        let mut hold = self.hold(entered, false)?;
        #[cfg(test)]
        self.reached(Point::Resuming);
        let view = hold.controller().resume(asking, chosen);
        Ok(hold.release(view))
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

    /// El controlador tomado por una acción que contó `entered` revocaciones
    /// al entrar, con el almacén ya cerrado si ha llegado alguna desde
    /// entonces.
    fn hold(&self, entered: u64, protective: bool) -> Result<Hold<'_>, Rejection> {
        let controller = self.controller_for(protective)?;
        Ok(Hold::over(self, controller, entered).closed_if_revoked())
    }

    /// Pone al día la sesión sin que la interfaz lo pida: el núcleo aplica
    /// el bloqueo por inactividad si toca y la cámara sigue a la pantalla
    /// que queda. Dice si el almacén está cerrado; con una acción a medias
    /// no toca nada y responde que no, porque ella dejará el estado. Un
    /// diálogo abierto no cuenta: el controlador está libre mientras la
    /// persona contesta, y la inactividad se aplica igual. Un controlador
    /// envenenado cuenta como bloqueado: se cierra lo que tuviera abierto y
    /// se retira la cámara.
    ///
    /// No hay revocaciones atrasadas que recoger aquí: cada una la aplicó
    /// quien tenía el controlador cuando llegó. La que llegue durante esta
    /// vuelta la aplica la vuelta, como cualquier otro dueño.
    pub(crate) fn settle_when_free(&self) -> bool {
        let seen = self.revocations();
        #[cfg(test)]
        self.reached(Point::Watching);
        let mut hold = match self.controller.try_lock() {
            Ok(controller) => Hold::over(self, controller, seen),
            Err(TryLockError::Poisoned(poisoned)) => {
                self.close_poisoned(&mut poisoned.into_inner());
                return true;
            }
            Err(TryLockError::WouldBlock) => return false,
        };
        let view = hold.controller().view();
        hold.release(view).locked
    }

    /// Hace la pregunta de una acción y devuelve lo que la persona eligió,
    /// si el núcleo la sigue esperando. Si no (la primera mitad salió con el
    /// almacén cerrado por una revocación o por inactividad, o lo cerraron
    /// después), no se pregunta nada y la segunda mitad recibe del núcleo la
    /// respuesta «bloqueado», como si la persona hubiera cerrado el diálogo.
    ///
    /// El diálogo se abre con el controlador suelto. Una revocación que
    /// llegue a partir de aquí lo encuentra libre, cierra el almacén en el
    /// acto, con el diálogo en pantalla o a punto de abrirse, y el núcleo
    /// descarta lo que la persona elija. Lo que no ocurre es que se pregunte
    /// por una sesión que ya estaba cerrada la última vez que se miró.
    fn ask(&self, asking: &Asking, entered: u64, dialogs: &dyn Dialogs) -> Option<PathBuf> {
        if !self.still_awaits(asking, entered) {
            return None;
        }
        #[cfg(test)]
        self.reached(Point::Asking);
        asking.put_to(dialogs)
    }

    /// Vuelve a tomar el controlador un instante y pregunta al núcleo si
    /// sigue esperando la respuesta de `asking`, con el almacén abierto en
    /// el momento de soltarlo. Entre las dos mitades pudo cerrar la sesión
    /// una revocación, el vigilante o una acción que protege; la revocación
    /// que llegue mientras se mira la aplica esta mirada antes de soltar. Un
    /// controlador envenenado no espera nada.
    fn still_awaits(&self, asking: &Asking, entered: u64) -> bool {
        let Ok(mut hold) = self.hold(entered, false) else {
            return false;
        };
        #[cfg(test)]
        self.reached(Point::Looking);
        let awaited = hold.controller().awaits(asking);
        let view = hold.controller().view();
        !hold.release(view).locked && awaited
    }

    /// Cierra lo que quedara abierto en un controlador cuyo candado envenenó
    /// un fallo anterior: el almacén, y con él el lector y la cámara. El
    /// fallo se anota una vez por proceso.
    fn close_poisoned(&self, controller: &mut Controller) {
        log_controller_poisoned(&self.poison_logged);
        controller.lock();
        self.gate().withdraw_camera();
    }

    /// Revoca sin avisar ni registrar: retira la cámara y cierra el almacén.
    /// No espera: con una acción a medias responde `Busy`, y es esa acción
    /// la que lo cierra antes de soltar el controlador.
    ///
    /// Anotar la revocación, retirar la cámara y probar el controlador
    /// ocurren con la puerta tomada. Quien lo tenga en ese instante no ha
    /// podido soltarlo sin la puerta, así que al ir a soltarlo ve la
    /// revocación anotada y cierra ([`hold`]).
    pub(crate) fn enforce_lock(&self) -> RevokeLock {
        let mut gate = self.gate();
        let seen = gate.revoke();
        lock_on_revoke(&self.controller, |controller| {
            // El cierre es trabajo: se hace sin la puerta.
            drop(gate);
            Hold::over(self, controller, seen).close();
        })
    }

    /// Como [`Shared::enforce_lock`], pero si una acción tiene tomado el
    /// controlador aguarda, `patience` como mucho, a que lo suelte y el
    /// almacén quede cerrado. Responde `Busy` solo si se agota el plazo.
    fn enforce_lock_within(&self, patience: Duration) -> RevokeLock {
        let outcome = self.enforce_lock();
        if outcome != RevokeLock::Busy {
            return outcome;
        }
        #[cfg(test)]
        self.reached(Point::Waiting);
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

    /// Una prueba puede intercalar algo en este punto del protocolo.
    #[cfg(test)]
    fn reached(&self, point: Point) {
        self.probe.reached(self, point);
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

#[cfg(test)]
pub(crate) mod tests;
