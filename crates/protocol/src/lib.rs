//! Dominio de SealedLines: documentos del formato, emisión, verificación,
//! importación de conversaciones y códigos. No toca el disco, no lee el
//! reloj y no abre ninguna fuente de azar por su cuenta: la hora llega por
//! parámetro y el azar de claves e identificadores por el puerto
//! [`Entropy`], que solo usa el módulo `entropy`. La excepción, dicha ahí,
//! son las sales de las revelaciones selectivas: las genera la biblioteca de
//! SD-JWT al emitir, con su propia fuente de azar.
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
/// Intercambio por códigos QR animados.
pub mod codes;
mod document;
mod entropy;
mod error;
mod format;
mod limits;
mod line;
pub mod shown;
mod source;
/// Soporte compartido de pruebas, solo con la característica `testing`.
#[cfg(feature = "testing")]
pub mod test_support;
/// Importación y revisión de conversaciones exportadas.
pub mod transcript;
mod viewer;
pub use document::{Carried, Declared, Envelope, Requested, altered_copy};
pub use entropy::{Entropy, EntropyUnavailable};
pub use error::Error;
pub use limits::{DELIVERY_LIMIT, LABEL_LIMIT, PREVIEW_LIFETIME, TEXT_LIMIT};
pub use line::{DeliveryKind, FrozenLine, Operation, VisibleLine};
pub use source::{Decision, Issued, SourceCase, SourcePreview};
pub use viewer::{
    Comparison, ImportResult, Permissions, Previous, PreviousStatus, RequestState,
    VerifiedDelivery, VerifiedInitial, ViewerCase, verify_initial, verify_initial_envelope,
};
