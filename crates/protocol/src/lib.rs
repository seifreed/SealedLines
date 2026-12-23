//! Lectura estructural v1. Ningún resultado de este módulo acredita una firma.
pub mod codes;
mod document;
mod error;
mod limits;
mod line;
pub mod metrics;
mod source;
#[cfg(feature = "testing")]
pub mod test_support;
pub mod transcript;
mod viewer;
pub use document::{Document, read_compact, read_document};
pub use error::Error;
pub use limits::{BUCKETS, DELIVERY_LIMIT, REQUEST_LIMIT, TEXT_LIMIT};
pub use line::{FrozenLine, Operation, VisibleLine};
pub use source::{SourceCase, SourcePreview};
pub use viewer::{
    Comparison, ImportResult, VerifiedDelivery, ViewerCase, verify_initial, verify_stored,
};
