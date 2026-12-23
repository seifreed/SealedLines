//! Lectura estructural v1. Ningún resultado de este módulo acredita una firma.
#![forbid(unsafe_code)]
/// Intercambio por códigos QR animados.
pub mod codes;
mod document;
mod error;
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
pub use document::{Document, read_compact, read_document};
pub use error::Error;
pub use limits::{DELIVERY_LIMIT, LABEL_LIMIT, REQUEST_LIMIT, TEXT_LIMIT};
pub use line::{FrozenLine, Operation, VisibleLine};
pub use source::{SourceCase, SourcePreview};
pub use viewer::{
    Comparison, ImportResult, RequestState, VerifiedDelivery, ViewerCase, verify_initial,
    verify_stored,
};
