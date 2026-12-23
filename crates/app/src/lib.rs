//! Servicio local: comprometer antes de escribir, recuperar sin volver a firmar.
//! Los casos de uso solo conocen el dominio y los puertos de [`ports`].
#![forbid(unsafe_code)]
/// Ejemplo ficticio en memoria, sin almacén ni archivos.
pub mod demo;
mod error;
mod export;
/// Ampliación: revisar, conceder o denegar una petición, e incorporarla.
pub mod grant;
/// Entrada: leer archivos elegidos, interpretar un sobre y aceptar una entrega.
pub mod import;
/// Entrega inicial: revisarla, emitirla y aceptarla.
pub mod initial;
/// Política de frases de los almacenes.
pub mod phrase;
/// Puertos: lo que los casos de uso piden al sistema.
pub mod ports;
/// Peticiones del lector: pedir, cancelar y reactivar.
pub mod request;
/// Salidas ya reservadas: enseñarlas o exportarlas otra vez sin firmar de nuevo.
pub mod retry;

pub use error::{AppError, DuressError, Malformed, VaultError};
pub use export::{ExportResult, Output};
pub use ports::Mode;

/// Destino de todos los eventos de la aplicación: el diagnóstico deriva de
/// él el campo `component`, que no depende del archivo que emite.
const LOG_TARGET: &str = concat!(module_path!(), "::app");

/// Dobles en memoria de los puertos, solo con la característica `testing`.
#[cfg(feature = "testing")]
pub mod test_support;
#[cfg(test)]
mod tests;
