//! Lectura estructural v1. Ningún resultado de este módulo acredita una firma.
pub mod app;
pub mod codes;
pub mod desktop;
mod document;
mod duress;
mod error;
mod limits;
mod line;
mod metrics;
mod privacy;
mod source;
#[cfg(test)]
mod test_support;
pub mod transcript;
pub mod vault;
mod viewer;
pub use document::{Document, read_compact, read_document};
pub use error::Error;
pub use limits::{BUCKETS, DELIVERY_LIMIT, REQUEST_LIMIT};
pub use line::{FrozenLine, Operation, VisibleLine};
pub use source::{SourceCase, SourcePreview};
pub use viewer::{Comparison, ImportResult, VerifiedDelivery, ViewerCase, verify_initial};
