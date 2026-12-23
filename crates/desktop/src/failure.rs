//! Fallos de una acción: el texto que ve la persona y el código estable que
//! sale en el diagnóstico.
use super::{
    routing::Unrouted,
    view::{Help, ImportReason},
};
use sealedlines_app::{
    AppError, Confirmation, DuressError, INPUT_CODE, Mode, VaultError, demo::DemoError,
};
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
const UI_CONFIRMATION: &str = "UI_CONFIRMATION";
/// No se pudo preparar el directorio privado.
const UI_DIRECTORY: &str = "UI_DIRECTORY";
/// El archivo de intercambio es de un tipo que este modo no abre.
const UI_EXCHANGE_KIND: &str = "UI_EXCHANGE_KIND";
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
    /// Texto para la persona.
    pub(super) message: String,
    /// Código estable para el diagnóstico.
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
            AppError::Protocol(error) => error.into(),
            AppError::Vault(error) => error.into(),
            AppError::Import(error) => error.into(),
            AppError::Codes(error) => error.into(),
            AppError::Input => fail(INPUT_CODE, "Archivo incompatible o ilegible"),
            AppError::ExchangeKind(Mode::Source) => {
                fail(UI_EXCHANGE_KIND, "En este modo solo se abren peticiones")
            }
            AppError::ExchangeKind(Mode::Viewer) => fail(
                UI_EXCHANGE_KIND,
                "En este modo solo se abren entregas o ampliaciones",
            ),
            AppError::Unconfirmed(Confirmation::NewPhrase) => {
                fail(UI_CONFIRMATION, "Repite la frase para crear el almacén")
            }
            AppError::Unconfirmed(Confirmation::Wipe) => {
                fail(UI_CONFIRMATION, "Confirma el borrado para continuar")
            }
            // Código y texto que este rechazo ha tenido siempre, de cuando
            // la regla vivía en el almacén.
            AppError::Unconfirmed(Confirmation::DeleteCase) => VaultError::Write.into(),
            AppError::ModeRequired => no_mode(),
            AppError::Directory => fail(UI_DIRECTORY, "No se puede preparar el directorio privado"),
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

/// Una acción que su familia no atiende es un defecto del controlador.
impl From<Unrouted> for Failure {
    fn from(_: Unrouted) -> Self {
        fail(UI_STATE, "Acción no disponible")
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
/// Fallos del ejemplo ficticio.
impl From<DemoError> for Failure {
    fn from(error: DemoError) -> Self {
        match error {
            DemoError::Protocol(error) => error.into(),
            DemoError::NotIssued => fail(DEMO_INTERNAL, "No se pudo crear el ejemplo"),
            DemoError::NoRequest => fail(DEMO_INTERNAL, "Petición ausente"),
            DemoError::NoDelivery => fail(DEMO_INTERNAL, "Entrega ausente"),
            DemoError::Encoding => fail(DEMO_INTERNAL, "El ejemplo no se pudo preparar"),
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
