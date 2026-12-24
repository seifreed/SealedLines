//! Servicio local: comprometer antes de escribir, recuperar sin volver a firmar.
//! Los casos de uso solo conocen el dominio y los puertos de [`ports`].
#![forbid(unsafe_code)]
// Lo que esta capa no puede tocar está en su `clippy.toml`. Se niega en el
// código de producción; las pruebas y su soporte leen reloj, disco y azar
// reales a propósito.
#![cfg_attr(
    not(any(test, feature = "testing")),
    deny(
        clippy::disallowed_methods,
        clippy::disallowed_types,
        clippy::disallowed_macros
    )
)]
/// Expedientes del almacén abierto: lista, apertura y borrado.
pub mod cases;
/// Envío por códigos: dibujar una salida y leer un envío con la cámara.
pub mod codes;
/// Ejemplo ficticio en memoria, sin almacén ni archivos.
pub mod demo;
/// Trabajo de la fuente antes de emitir: conversación, tramo y borrador.
pub mod drafting;
mod error;
mod export;
/// Ampliación: revisar, conceder o denegar una petición, e incorporarla.
pub mod grant;
/// Entrada: leer archivos elegidos, interpretar un sobre y aceptar una entrega.
pub mod import;
/// Entrega inicial: revisarla, emitirla y aceptarla.
pub mod initial;
mod operation;
/// Política de frases de los almacenes.
pub mod phrase;
/// Política de sesión: inactividad y vigencia de las vistas de consentimiento.
pub mod policy;
/// Puertos: lo que los casos de uso piden al sistema.
pub mod ports;
/// Peticiones del lector: pedir, cancelar y reactivar.
pub mod request;
/// Salidas ya reservadas: enseñarlas o exportarlas otra vez sin firmar de nuevo.
pub mod retry;
/// Sesión: abrir o crear el almacén, coacción y borrado de pánico.
pub mod session;

pub use error::{AppError, CONFIRMATION_CODE, Confirmation, DuressError, INPUT_CODE, VaultError};
pub use export::{ExportResult, Output, destination_taken};
pub use operation::{OperationId, Reservation, ReservedOutput};
pub use ports::Mode;

/// Destino de todos los eventos de la aplicación: el diagnóstico deriva de
/// él el campo `component`, que no depende del archivo que emite.
const LOG_TARGET: &str = concat!(module_path!(), "::app");

/// Dobles en memoria de los puertos, solo con la característica `testing`.
#[cfg(feature = "testing")]
pub mod test_support;
#[cfg(test)]
mod tests;
