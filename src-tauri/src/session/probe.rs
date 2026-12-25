//! Puntos de pausa de las pruebas: los sitios del protocolo de la sesión en
//! los que una prueba intercala otra cosa (una revocación, el vigilante) sin
//! depender del reloj. Solo `Unlatching` está dentro de la puerta: quien lo
//! use no puede tomarla ni revocar. Solo existe en las
//! pruebas; el producto no compila ni el tipo ni las llamadas.
use super::Shared;
use std::sync::{Arc, Mutex, PoisonError};

/// Sitio del protocolo que una acción, el vigilante o una revocación acaba
/// de alcanzar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Point {
    /// La acción contó las revocaciones y aún no tiene turno ni controlador.
    Entered,
    /// Tiene el controlador y aún no ha empezado su primera mitad.
    Taken,
    /// La primera mitad terminó y el controlador sigue tomado.
    Begun,
    /// Un dueño aplicó las revocaciones que vio y va a soltar el controlador,
    /// por su salida ordenada o porque se destruye sin ella.
    Leaving,
    /// La primera mitad soltó el controlador para preguntar.
    Released,
    /// Se mira, con el controlador tomado, si el núcleo espera la respuesta.
    Looking,
    /// Se va a abrir el diálogo, con el controlador suelto.
    Asking,
    /// La persona contestó y la segunda mitad aún no tiene el controlador.
    Answered,
    /// La segunda mitad tiene el controlador y aún no ha contestado al núcleo.
    Resuming,
    /// El vigilante va a contar las revocaciones y a probar el controlador.
    Watching,
    /// Una revocación encontró el controlador tomado y va a esperarlo.
    Waiting,
    /// Un dueño ya soltó el controlador y va a soltar la puerta, aún tomada.
    Unlatching,
}

type Hook = Arc<dyn Fn(&Shared, Point) + Send + Sync>;

/// Lo que la prueba quiere que ocurra al pasar por cada punto.
#[derive(Default)]
pub(super) struct Probe {
    hook: Mutex<Option<Hook>>,
}

impl Probe {
    /// Avisa a la prueba, si ha dejado algo que hacer.
    pub(super) fn reached(&self, shared: &Shared, point: Point) {
        let hook = self
            .hook
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        if let Some(hook) = hook {
            hook(shared, point);
        }
    }

    /// Deja `hook` para todos los puntos que se alcancen desde ahora.
    pub(super) fn set(&self, hook: impl Fn(&Shared, Point) + Send + Sync + 'static) {
        *self.hook.lock().unwrap_or_else(PoisonError::into_inner) = Some(Arc::new(hook));
    }
}
