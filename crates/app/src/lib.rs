//! Servicio local: comprometer antes de escribir, recuperar sin volver a firmar.
//! Los casos de uso solo conocen el dominio y los puertos de [`ports`].
#![forbid(unsafe_code)]
pub mod demo;
mod error;
mod export;
pub mod grant;
pub mod import;
pub mod initial;
pub mod ports;
pub mod request;
pub mod retry;

pub use error::{AppError, DuressError, Malformed, VaultError};
pub use export::{ExportResult, Output};
pub use ports::Mode;

/// Destino de todos los eventos de la aplicación: el diagnóstico deriva de
/// él el campo `component`, que no depende del archivo que emite.
const LOG_TARGET: &str = concat!(module_path!(), "::app");

#[cfg(feature = "testing")]
pub mod test_support;
#[cfg(test)]
mod tests;
