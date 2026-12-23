//! Fallos de una acción: el texto que ve la persona y el código estable que
//! sale en el diagnóstico.
use crate::{
    app::AppError, codes::CodeError, store::duress::DuressError, store::vault::VaultError,
    transcript::ImportError,
};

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
/// El archivo de intercambio no tiene la forma esperada.
pub(super) const UI_DOCUMENT: &str = "UI_DOCUMENT";
/// El archivo de intercambio es de un tipo que este modo no abre.
pub(super) const UI_EXCHANGE_KIND: &str = "UI_EXCHANGE_KIND";
/// No se pudo preparar el directorio privado.
pub(super) const UI_DIRECTORY: &str = "UI_DIRECTORY";
/// Fallo interno del ejemplo ficticio.
pub(super) const DEMO_INTERNAL: &str = "DEMO_INTERNAL";
/// El verificador del ejemplo aceptó una copia que debía rechazar.
pub(super) const DEMO_VERIFIER: &str = "DEMO_VERIFIER";

const NO_MODE: &str = "Elige un modo";
const NO_IMPORT: &str = "Importa una conversación";
const NO_DEMO: &str = "Abre el ejemplo ficticio";
const BAD_FORMAT: &str = "Formato incompatible";
const BAD_REFERENCE: &str = "Referencia inválida";
const BAD_DELIVERY: &str = "Entrega inválida";
const BAD_POSITIONS: &str = "Posiciones inválidas";

/// Fallo de una acción: `message` es el texto que ve el usuario y `code` el
/// código estable que sale en el diagnóstico. El mensaje nunca se registra.
pub(super) struct Failure {
    pub(super) message: String,
    pub(super) code: &'static str,
}

/// Errores del núcleo que ya traen su propio código estable.
macro_rules! failure_from_coded {
    ($($error:ty),+ $(,)?) => {$(
        impl From<$error> for Failure {
            fn from(error: $error) -> Self {
                Self {
                    message: error.to_string(),
                    code: error.code(),
                }
            }
        }
    )+};
}
failure_from_coded!(crate::Error, VaultError, ImportError, CodeError, AppError);

impl From<DuressError> for Failure {
    fn from(error: DuressError) -> Self {
        Self {
            message: error.to_string(),
            code: UI_INPUT,
        }
    }
}

/// Fallo detectado en el propio controlador, con un código explícito.
pub(super) fn fail(code: &'static str, message: &'static str) -> Failure {
    Failure {
        message: message.into(),
        code,
    }
}
/// Fallo de una biblioteca ajena en el ejemplo ficticio. La interfaz conserva
/// su texto; el diagnóstico solo recibe el código.
pub(super) fn demo_internal(error: impl std::fmt::Display) -> Failure {
    Failure {
        message: error.to_string(),
        code: DEMO_INTERNAL,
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
pub(super) fn bad_format() -> Failure {
    fail(UI_DOCUMENT, BAD_FORMAT)
}
pub(super) fn bad_reference() -> Failure {
    fail(UI_DOCUMENT, BAD_REFERENCE)
}
pub(super) fn bad_delivery() -> Failure {
    fail(UI_DOCUMENT, BAD_DELIVERY)
}
pub(super) fn bad_positions() -> Failure {
    fail(UI_DOCUMENT, BAD_POSITIONS)
}
