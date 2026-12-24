//! El controlador tomado y la puerta que ordena a quien lo tiene con quien
//! revoca (decisión 0045).
//!
//! La puerta es un candado que solo se toma un instante y nunca durante un
//! trabajo: guarda cuántas revocaciones han llegado y el permiso de cámara.
//! Quien revoca anota la suya y prueba a tomar el controlador **con la
//! puerta tomada**; quien tiene el controlador solo puede soltarlo **con la
//! puerta tomada** y habiendo aplicado todas las anotadas. Las dos cosas no
//! se cruzan: o el dueño ve la revocación antes de soltar y cierra él, o ya
//! ha soltado y quien revoca encuentra el controlador libre y cierra ella.
//! No hay revocación que se quede sin dueño.
use super::Shared;
#[cfg(test)]
use super::probe::Point;
use sealedlines_desktop::{Controller, Screen, Step, View};
use std::sync::MutexGuard;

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

    /// Retira la cámara sin anotar ninguna revocación.
    pub(super) fn withdraw_camera(&mut self) {
        self.reader_open = false;
    }
}

/// El controlador tomado por una acción, por el vigilante o por una
/// revocación que lo encontró libre.
///
/// `seen` es la cuenta de revocaciones que este dueño tiene por aplicadas.
/// Se lee **antes** de tomar el controlador, y solo avanza dentro de este
/// módulo, pegada al cierre del almacén y sin que después se ejecute nada
/// que pueda abrirlo. El candado del controlador solo se suelta en
/// [`Hold::leave`], con la puerta tomada y `seen` al día.
#[must_use]
pub(super) struct Hold<'shared> {
    shared: &'shared Shared,
    controller: MutexGuard<'shared, Controller>,
    seen: u64,
}

impl<'shared> Hold<'shared> {
    /// El controlador recién tomado por quien, antes de tomarlo, contó
    /// `seen` revocaciones.
    pub(super) fn over(
        shared: &'shared Shared,
        controller: MutexGuard<'shared, Controller>,
        seen: u64,
    ) -> Self {
        Self {
            shared,
            controller,
            seen,
        }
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
            match self.leave(reader_open(&view)) {
                Ok(()) => return view,
                Err(still_held) => self = still_held,
            }
        }
    }

    /// Suelta el controlador con lo que deja la primera mitad de una acción.
    /// La que termina sale con su vista. La que pregunta sale preguntando
    /// solo si el almacén sigue abierto en el momento de soltar; si lo cerró
    /// una revocación, o venció la inactividad, no se pregunta nada y la
    /// acción termina aquí con la respuesta que da el núcleo a un diálogo
    /// contestado tras el cierre.
    pub(super) fn release_step(mut self, step: Step) -> Step {
        let asking = match step {
            Step::Done(view) => return Step::Done(Box::new(self.release(*view))),
            Step::Ask(asking) => asking,
        };
        loop {
            self.catch_up();
            let current = self.controller.view();
            if current.locked {
                break;
            }
            #[cfg(test)]
            self.shared.reached(Point::LeavingToAsk);
            match self.leave(reader_open(&current)) {
                Ok(()) => return Step::Ask(asking),
                Err(still_held) => self = still_held,
            }
        }
        let refused = self.controller.resume(asking, None);
        Step::Done(Box::new(self.release(refused)))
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

    /// Suelta el controlador si no queda ninguna revocación por aplicar, y
    /// deja la cámara como diga `camera`. Mirar, publicar y soltar ocurren
    /// con la puerta tomada: una revocación o llegó antes, y se devuelve el
    /// controlador sin soltar para aplicarla, o llega después y lo encuentra
    /// libre, con su retirada de la cámara posterior a esta publicación.
    fn leave(self, camera: bool) -> Result<(), Self> {
        let mut gate = self.shared.gate();
        if gate.revocations != self.seen {
            drop(gate);
            return Err(self);
        }
        gate.reader_open = camera;
        drop(self.controller);
        Ok(())
    }
}

/// El lector de códigos está en pantalla y el almacén sigue abierto.
pub(super) fn reader_open(view: &View) -> bool {
    !view.locked && matches!(view.screen, Screen::Scan { .. })
}
