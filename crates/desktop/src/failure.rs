//! Fallos de una acción: el texto que ve la persona y el código estable que
//! sale en el diagnóstico.
use super::view::{Help, ImportReason};
use sealedlines_app::{AppError, DuressError, Malformed, VaultError, demo::DemoError};
use sealedlines_protocol::{codes::CodeError, transcript::ImportError};

/// La acción no corresponde a lo que hay en pantalla o en memoria.
pub(super) const UI_STATE: &str = "UI_STATE";
/// Falta elegir modo o la acción pertenece al otro.
pub(super) const UI_MODE: &str = "UI_MODE";
/// El almacén está bloqueado.
pub(super) const UI_LOCKED: &str = "UI_LOCKED";
/// Un valor escrito por la persona no es admisible.
pub(super) const UI_INPUT: &str = "UI_INPUT";
/// La vista de consentimiento falta, caducó o no es la que se decide.
pub(super) const UI_TICKET: &str = "UI_TICKET";
/// Falta una confirmación expresa.
pub(super) const UI_CONFIRMATION: &str = "UI_CONFIRMATION";
/// No se pudo preparar el directorio privado.
pub(super) const UI_DIRECTORY: &str = "UI_DIRECTORY";
/// Fallo interno del ejemplo ficticio.
const DEMO_INTERNAL: &str = "DEMO_INTERNAL";
/// El verificador del ejemplo aceptó una copia que debía rechazar.
const DEMO_VERIFIER: &str = "DEMO_VERIFIER";

const NO_MODE: &str = "Elige un modo";
const NO_IMPORT: &str = "Importa una conversación";
const NO_DEMO: &str = "Abre el ejemplo ficticio";

/// Fallo de una acción: `message` es el texto que ve el usuario y `code` el
/// código estable que sale en el diagnóstico. El mensaje nunca se registra.
pub(super) struct Failure {
    pub(super) message: String,
    pub(super) code: &'static str,
    /// Ayuda que la interfaz debe enseñar junto al mensaje.
    pub(super) help: Option<Help>,
}

/// Errores del núcleo que ya traen su propio código estable.
macro_rules! failure_from_coded {
    ($($error:ty),+ $(,)?) => {$(
        impl From<$error> for Failure {
            fn from(error: $error) -> Self {
                Self {
                    message: error.to_string(),
                    code: error.code(),
                    help: None,
                }
            }
        }
    )+};
}
failure_from_coded!(sealedlines_protocol::Error, VaultError, CodeError);

/// La ayuda de exportación acompaña a los fallos de lectura del archivo. Los
/// de revisión no la llevan: la conversación ya se leyó.
fn import_help(error: ImportError) -> Option<Help> {
    let reason = match error {
        ImportError::Input => ImportReason::Input,
        ImportError::Encoding => ImportReason::Encoding,
        ImportError::Header => ImportReason::Header,
        ImportError::Json => ImportReason::Json,
        ImportError::Size => ImportReason::Size,
        ImportError::Count => ImportReason::Count,
        ImportError::Range
        | ImportError::Barrier
        | ImportError::Participants
        | ImportError::Review
        | ImportError::DateOrder => return None,
    };
    Some(Help::Import { reason })
}
impl From<ImportError> for Failure {
    fn from(error: ImportError) -> Self {
        Self {
            message: error.to_string(),
            code: error.code(),
            help: import_help(error),
        }
    }
}
impl From<AppError> for Failure {
    fn from(error: AppError) -> Self {
        match error {
            AppError::Import(error) => error.into(),
            other => Self {
                message: other.to_string(),
                code: other.code(),
                help: None,
            },
        }
    }
}

impl From<DuressError> for Failure {
    fn from(error: DuressError) -> Self {
        Self {
            message: error.to_string(),
            code: UI_INPUT,
            help: None,
        }
    }
}

/// Fallo detectado en el propio controlador, con un código explícito.
pub(super) fn fail(code: &'static str, message: &'static str) -> Failure {
    Failure {
        message: message.into(),
        code,
        help: None,
    }
}
/// Fallos del ejemplo ficticio. De uno interno la interfaz conserva el
/// texto; el diagnóstico solo recibe el código.
impl From<DemoError> for Failure {
    fn from(error: DemoError) -> Self {
        match error {
            DemoError::Protocol(error) => error.into(),
            DemoError::Internal(message) => Self {
                message,
                code: DEMO_INTERNAL,
                help: None,
            },
            DemoError::Delivery => AppError::Malformed(Malformed::Delivery).into(),
            DemoError::NotGranted => fail(UI_STATE, "Autoriza primero el contexto ficticio"),
            DemoError::VerifierAccepted => fail(
                DEMO_VERIFIER,
                "El ensayo no ha conservado la lectura válida",
            ),
        }
    }
}

pub(super) fn no_mode() -> Failure {
    fail(UI_MODE, NO_MODE)
}
pub(super) fn no_import() -> Failure {
    fail(UI_STATE, NO_IMPORT)
}
pub(super) fn no_demo() -> Failure {
    fail(UI_STATE, NO_DEMO)
}
