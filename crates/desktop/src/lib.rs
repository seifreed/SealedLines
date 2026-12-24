//! Controlador local sin ventana. React solo recibe proyecciones por lista positiva.
#![forbid(unsafe_code)]
// Lo que esta capa no puede tocar está en su `clippy.toml`. Se niega en el
// código de producción; las pruebas y su soporte leen reloj, disco y azar
// reales a propósito.
#![cfg_attr(
    not(test),
    deny(
        clippy::disallowed_methods,
        clippy::disallowed_types,
        clippy::disallowed_macros
    )
)]
mod action;
mod bridge;
mod controller;
mod failure;
mod handlers;
mod ids;
mod question;
mod session;
mod view;

pub use action::{Action, DesktopMode, WipeScope, payload};
pub use bridge::{Rejection, UiErrorKind, UiEvent, WatchFlag};
pub use controller::{Adapters, Controller};
pub use question::{Asking, Dialogs, FileKind, Question, Step};
pub use view::{
    CaseSummary, CaseView, CodeMatrix, Comparison, DateOrder, DemoPhase, DemoScript, Exposure,
    Help, ImportReason, ImportWarning, Limits, Line, Notice, OperationKind, OperationView,
    PreviewView, PreviousOption, PreviousStatus, Profile, Purpose, RangeBounds, Refusal,
    RequestState, RequestView, ReviewRow, Screen, Segment, View,
};

/// Destino de todos los eventos del controlador: el diagnóstico deriva de él
/// el campo `component`, que no depende del archivo que emite.
const LOG_TARGET: &str = concat!(module_path!(), "::desktop");

#[cfg(test)]
mod tests;
