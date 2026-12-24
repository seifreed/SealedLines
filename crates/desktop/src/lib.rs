//! Controlador local sin ventana. React solo recibe proyecciones por lista positiva.
#![forbid(unsafe_code)]
mod action;
mod bridge;
mod controller;
mod failure;
mod handlers;
mod ids;
mod session;
mod view;

pub use action::{Action, DesktopMode, WipeScope, payload};
pub use bridge::{Rejection, UiErrorKind, UiEvent, WatchFlag};
pub use controller::{Adapters, Controller, Dialogs, FileKind};
pub use view::{
    CaseSummary, CaseView, CodeMatrix, Comparison, DateOrder, DemoPhase, DemoScript, Exposure,
    Help, ImportReason, ImportWarning, Limits, Line, Notice, OperationKind, PreviewView,
    PreviousOption, PreviousStatus, Profile, Purpose, RangeBounds, Refusal, RequestState,
    ReviewRow, Screen, Segment, View,
};

/// Destino de todos los eventos del controlador: el diagnóstico deriva de él
/// el campo `component`, que no depende del archivo que emite.
const LOG_TARGET: &str = concat!(module_path!(), "::desktop");

#[cfg(test)]
mod tests;
