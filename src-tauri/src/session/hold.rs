//! El controlador tomado y la puerta que ordena a quien lo tiene con quien
//! revoca (decisión 0045).
//!
//! La puerta es un candado que solo se toma un instante y nunca durante un
//! trabajo: guarda cuántas revocaciones han llegado y el permiso de cámara.
//! Quien revoca anota la suya y prueba a tomar el controlador **con la
//! puerta tomada**; quien tiene el controlador solo lo suelta **con la
//! puerta tomada** y habiendo aplicado todas las anotadas. Las dos cosas no
//! se cruzan: o el dueño ve la revocación antes de soltar y cierra él, o ya
//! ha soltado y quien revoca encuentra el controlador libre y cierra ella.
//!
//! Qué lo sostiene. El candado del controlador es privado de este archivo
//! ([`Kept`]) y ninguna función lo entrega, ni a él ni a su guarda: las
//! tres tomas (`lock` en [`Hold::waiting`], `try_lock` en `Hold::taken_if_free`
//! para el vigilante y para quien revoca) están escritas aquí. Fuera de este
//! archivo el controlador solo se obtiene dentro de un [`Hold`], y un
//! `Hold` no tiene otra forma de dejar de existir que su `Drop`, que suelta
//! el candado con la puerta tomada y la cuenta al día. Vale para la salida
//! ordenada ([`Hold::release`]), para un `Hold` soltado sin ella (un
//! `return`, un `?`, un `drop`) y para el que se deshace porque su dueño
//! falló: en esos dos casos el `Drop` cierra antes el almacén y retira la
//! cámara. Vale también con el candado envenenado, que se toma igual.
//!
//! Lo único que queda fuera es que falle el propio cierre del almacén
//! dentro del `Drop`. Si ocurre mientras ya se deshace otro fallo, el
//! proceso termina, y con él la memoria del almacén. Si ocurre en un `Hold`
//! soltado sin fallo previo, el candado se suelta envenenado y sin puerta, y
//! el almacén puede seguir abierto hasta que alguien tome el controlador:
//! como mucho el vigilante, en su siguiente vuelta.
#[cfg(test)]
use super::probe::Point;
use super::revoke::RevokeLock;
use super::{Shared, log_controller_poisoned};
use sealedlines_desktop::{Controller, Screen, View};
use std::sync::{Mutex, MutexGuard, TryLockError};

/// El controlador del núcleo tras su candado. El candado no sale de este
/// archivo: quien quiera el controlador lo recibe en un [`Hold`].
pub(super) struct Kept {
    controller: Mutex<Controller>,
}

impl Kept {
    pub(super) fn new(controller: Controller) -> Self {
        Self {
            controller: Mutex::new(controller),
        }
    }

    /// El candado sin protocolo, para que una prueba mire el almacén o
    /// envenene el candado. El producto no lo compila.
    #[cfg(test)]
    pub(super) fn unguarded(&self) -> &Mutex<Controller> {
        &self.controller
    }
}

/// Lo que guarda la puerta.
#[derive(Default)]
pub(super) struct Gate {
    /// Revocaciones llegadas desde el arranque. Solo crece: ninguna se
    /// borra, y aplicarlas es cosa de cada dueño del controlador, que
    /// recuerda hasta cuál ha cerrado.
    revocations: u64,
    /// El núcleo tiene abierto el lector de códigos: única situación en la
    /// que la vista web puede recibir la cámara.
    reader_open: bool,
}

impl Gate {
    /// Cuántas revocaciones han llegado.
    pub(super) fn revocations(&self) -> u64 {
        self.revocations
    }

    /// La cámara está concedida.
    pub(super) fn reader_is_open(&self) -> bool {
        self.reader_open
    }

    /// Anota una revocación y retira la cámara. Devuelve la cuenta que
    /// queda, que ya incluye esta.
    pub(super) fn revoke(&mut self) -> u64 {
        self.revocations = self.revocations.wrapping_add(1);
        self.reader_open = false;
        self.revocations
    }

    /// Retira la cámara sin anotar ninguna revocación, para que una prueba
    /// vea que la vuelve a conceder quien suelta. El producto no lo compila.
    #[cfg(test)]
    pub(super) fn withdraw_camera(&mut self) {
        self.reader_open = false;
    }
}

/// El controlador tomado por una acción, por el vigilante o por una
/// revocación que lo encontró libre.
///
/// `seen` es la cuenta de revocaciones que este dueño tiene por aplicadas.
/// Se lee **antes** de tomar el controlador, o en el mismo tramo de puerta
/// en que se prueba, y solo avanza dentro de este módulo, pegada al cierre
/// del almacén y sin que después se ejecute nada más que proyectar la vista
/// y soltar. El candado del controlador solo se suelta al destruirse el
/// `Hold`, con la puerta tomada y `seen` al día.
#[must_use]
pub(super) struct Hold<'shared> {
    shared: &'shared Shared,
    // El orden de estos dos campos es el orden en que se sueltan: primero
    // el controlador y después la puerta que `leave` dejó tomada.
    controller: MutexGuard<'shared, Controller>,
    leaving: Option<Latch<'shared>>,
    seen: u64,
    /// El candado estaba envenenado por un fallo anterior.
    recovered: bool,
}

impl<'shared> Hold<'shared> {
    /// Espera el controlador para quien, antes de pedirlo, contó `seen`
    /// revocaciones. Un candado envenenado se toma igual, con el almacén
    /// ya cerrado ([`Hold::was_poisoned`]).
    pub(super) fn waiting(shared: &'shared Shared, seen: u64) -> Self {
        match shared.controller.controller.lock() {
            Ok(controller) => Self::over(shared, controller, seen),
            Err(poisoned) => Self::recovered(shared, poisoned.into_inner(), seen),
        }
    }

    /// El controlador, si está libre, con la cuenta de revocaciones de este
    /// instante: contar y probar ocurren en el mismo tramo de puerta, así
    /// que ninguna revocación cae entre las dos cosas. Es como lo toma el
    /// vigilante, que no tiene nada anterior que aplicar.
    pub(super) fn if_free(shared: &'shared Shared) -> Option<Self> {
        let gate = shared.gate();
        let seen = gate.revocations;
        Self::taken_if_free(shared, gate, seen)
    }

    /// Anota una revocación, retira la cámara y prueba el controlador, todo
    /// con la puerta tomada. Si está libre, cierra el almacén y lo suelta
    /// como cualquier dueño; si un fallo anterior lo envenenó, lo toma igual
    /// que los demás ([`Hold::recovered`]) y responde `Recovered`; si lo
    /// tiene otro, responde `Busy` y es ese otro quien cierra al soltar.
    pub(super) fn revoke(shared: &'shared Shared) -> RevokeLock {
        let mut gate = shared.gate();
        let seen = gate.revoke();
        let Some(hold) = Self::taken_if_free(shared, gate, seen) else {
            return RevokeLock::Busy;
        };
        let outcome = if hold.was_poisoned() {
            RevokeLock::Recovered
        } else {
            RevokeLock::Locked
        };
        hold.close();
        outcome
    }

    /// Prueba el controlador con la puerta `gate` tomada y la suelta. Si
    /// estaba libre, o envenenado, lo devuelve tomado por un dueño que
    /// tiene vistas `seen` revocaciones. Entre probar y construir el `Hold`
    /// solo se suelta la puerta: lo que venga después (cerrar, anotar) es
    /// trabajo, se hace sin ella y con el `Hold` ya construido.
    fn taken_if_free(
        shared: &'shared Shared,
        gate: MutexGuard<'shared, Gate>,
        seen: u64,
    ) -> Option<Self> {
        let taken = shared.controller.controller.try_lock();
        drop(gate);
        match taken {
            Ok(controller) => Some(Self::over(shared, controller, seen)),
            Err(TryLockError::Poisoned(poisoned)) => {
                Some(Self::recovered(shared, poisoned.into_inner(), seen))
            }
            Err(TryLockError::WouldBlock) => None,
        }
    }

    fn over(
        shared: &'shared Shared,
        controller: MutexGuard<'shared, Controller>,
        seen: u64,
    ) -> Self {
        Self {
            shared,
            controller,
            leaving: None,
            seen,
            recovered: false,
        }
    }

    /// El controlador sacado de un candado que envenenó un fallo anterior:
    /// antes que nada se cierra lo que quedara abierto, y el fallo se anota
    /// una vez por proceso. La cámara la retira la salida de este dueño. El
    /// `Hold` existe antes de cerrar y de anotar: si algo de eso fallara, la
    /// guarda no se soltaría desnuda, sino por su `Drop`.
    fn recovered(
        shared: &'shared Shared,
        controller: MutexGuard<'shared, Controller>,
        seen: u64,
    ) -> Self {
        let mut hold = Self::over(shared, controller, seen);
        hold.recovered = true;
        hold.controller.lock();
        log_controller_poisoned(&shared.poison_logged);
        hold
    }

    /// El candado estaba envenenado: el almacén ya está cerrado, y el
    /// estado de la acción que falló a medias no se da por bueno.
    pub(super) fn was_poisoned(&self) -> bool {
        self.recovered
    }

    /// Cierra el almacén si ha llegado alguna revocación desde que este
    /// dueño empezó, para que lo que haga a continuación no toque un almacén
    /// que ya debía estar cerrado. No la da por aplicada: si después abre
    /// uno, [`Hold::release`] lo cierra.
    pub(super) fn closed_if_revoked(mut self) -> Self {
        if self.shared.revocations() != self.seen {
            self.controller.lock();
        }
        self
    }

    /// El controlador, para ejecutar en él una mitad de una acción.
    pub(super) fn controller(&mut self) -> &mut Controller {
        &mut self.controller
    }

    /// Suelta el controlador y devuelve la vista que vale: `view`, o la del
    /// almacén cerrado si entretanto llegó una revocación. La cámara queda
    /// como diga esa vista.
    pub(super) fn release(mut self, mut view: View) -> View {
        loop {
            if self.catch_up() {
                view = self.after_closing(view);
            }
            #[cfg(test)]
            self.shared.reached(Point::Leaving);
            if self.leave(reader_open(&view)) {
                return view;
            }
        }
    }

    /// Suelta el controlador para ir a preguntar a la persona, con la
    /// cámara como diga la pantalla del momento: elegir un archivo desde el
    /// lector lo cierra, y la cámara se retira ya, no cuando conteste. Si
    /// una revocación cerró el almacén, sale cerrado, y quien pregunta lo
    /// ve al mirar ([`Shared::run`]).
    pub(super) fn release_to_ask(mut self) {
        let current = self.controller.view();
        let _shown = self.release(current);
    }

    /// Cierra el almacén y suelta el controlador.
    pub(super) fn close(mut self) {
        self.controller.lock();
        let closed = self.controller.view();
        let _closed = self.release(closed);
    }

    /// Aplica las revocaciones llegadas desde `seen`: cierra el almacén y
    /// las da por vistas. Dice si había alguna.
    fn catch_up(&mut self) -> bool {
        let arrived = self.shared.revocations();
        if arrived == self.seen {
            return false;
        }
        self.seen = arrived;
        self.controller.lock();
        true
    }

    /// La vista tras cerrar por una revocación. Cerrar cambia la pantalla,
    /// no lo que le pasó a la acción: su fallo, con su código y su ayuda,
    /// sigue en la vista que vuelve. Un borrado de pánico que no se completó
    /// no puede contestarse como si nada porque la sesión se revocara a la
    /// vez (decisión 0043).
    fn after_closing(&mut self, view: View) -> View {
        View {
            error: view.error,
            error_code: view.error_code,
            help: view.help,
            ..self.controller.view()
        }
    }

    /// Deja el controlador listo para soltarse si no queda ninguna
    /// revocación por aplicar, con la cámara como diga `camera`. Mirar y
    /// publicar ocurren con la puerta tomada, y la puerta se queda tomada
    /// hasta que el `Hold` se destruye y suelta el controlador: una
    /// revocación o llegó antes, y aquí se responde que no para aplicarla, o
    /// llega después y lo encuentra libre, con su retirada de la cámara
    /// posterior a esta publicación. Tras un sí no se hace nada más con este
    /// `Hold`: la puerta sigue tomada.
    fn leave(&mut self, camera: bool) -> bool {
        let mut gate = self.shared.gate();
        if gate.revocations != self.seen {
            return false;
        }
        gate.reader_open = camera;
        self.leaving = Some(Latch {
            _gate: gate,
            #[cfg(test)]
            shared: self.shared,
        });
        true
    }

    /// La salida de un `Hold` que nadie soltó con [`Hold::release`]: su
    /// dueño falló o volvió sin hacerlo. No hay vista que publicar, así que
    /// se cierra el almacén, se aplican las revocaciones llegadas y la
    /// cámara queda retirada.
    fn abandon(&mut self) {
        self.controller.lock();
        loop {
            self.catch_up();
            #[cfg(test)]
            self.shared.reached(Point::Leaving);
            if self.leave(false) {
                return;
            }
        }
    }
}

/// El único sitio donde se suelta el candado del controlador. Si
/// [`Hold::leave`] no dejó la puerta tomada, lo hace aquí
/// [`Hold::abandon`]; después se sueltan los campos en su orden, el
/// controlador antes que la puerta.
impl Drop for Hold<'_> {
    fn drop(&mut self) {
        if self.leaving.is_none() {
            self.abandon();
        }
    }
}

/// La puerta que [`Hold::leave`] dejó tomada hasta que el controlador se
/// suelte. Es el último campo de su `Hold` en soltarse.
struct Latch<'shared> {
    _gate: MutexGuard<'shared, Gate>,
    #[cfg(test)]
    shared: &'shared Shared,
}

/// Solo en pruebas: avisa cuando la puerta va a soltarse, para que una
/// prueba compruebe que el controlador ya está libre en ese instante.
#[cfg(test)]
impl Drop for Latch<'_> {
    fn drop(&mut self) {
        self.shared.reached(Point::Unlatching);
    }
}

/// El lector de códigos está en pantalla y el almacén sigue abierto.
pub(super) fn reader_open(view: &View) -> bool {
    !view.locked && matches!(view.screen, Screen::Scan { .. })
}
