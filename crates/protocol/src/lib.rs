//! Dominio de SealedLines: documentos del formato, emisión, verificación,
//! importación de conversaciones y códigos. No toca el disco ni el reloj, y
//! todo su azar sale de un único módulo.
#![forbid(unsafe_code)]
/// Intercambio por códigos QR animados.
pub mod codes;
mod document;
mod entropy;
mod error;
mod format;
mod limits;
mod line;
/// Medida de duraciones para el diagnóstico.
pub mod metrics;
mod source;
/// Soporte compartido de pruebas, solo con la característica `testing`.
#[cfg(feature = "testing")]
pub mod test_support;
/// Importación y revisión de conversaciones exportadas.
pub mod transcript;
mod viewer;
pub use document::{Declared, Envelope, altered_copy};
pub use error::Error;
pub use limits::{DELIVERY_LIMIT, LABEL_LIMIT, PREVIEW_LIFETIME, REQUEST_LIMIT, TEXT_LIMIT};
pub use line::{FrozenLine, Operation, VisibleLine};
pub use source::{Decision, Issued, SourceCase, SourcePreview};
pub use viewer::{
    Comparison, ImportResult, RequestState, VerifiedDelivery, ViewerCase, verify_initial,
};
