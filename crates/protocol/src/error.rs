//! Error del protocolo: un código estable y el texto que ve el usuario.
use std::fmt;

/// Motivo por el que el dominio rechaza un documento o una operación.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    Format,
    Version,
    Limit,
    Profile,
    Signature,
    UnknownReceipt,
    ReceiptConflict,
    CompareMismatch,
    RequestMismatch,
    AlreadyExposed,
    StalePreview,
    ConsentRequired,
    Filler,
}

impl Error {
    /// Código estable para diagnóstico; no contiene datos del usuario.
    pub fn code(self) -> &'static str {
        match self {
            Self::Format => "PROTO_FORMAT",
            Self::Version => "PROTO_VERSION",
            Self::Limit => "PROTO_LIMIT",
            Self::Profile => "PROTO_PROFILE",
            Self::Signature => "PROTO_SIGNATURE",
            Self::UnknownReceipt => "PROTO_UNKNOWN_RECEIPT",
            Self::ReceiptConflict => "PROTO_RECEIPT_CONFLICT",
            Self::CompareMismatch => "PROTO_COMPARE_MISMATCH",
            Self::RequestMismatch => "PROTO_REQUEST_MISMATCH",
            Self::AlreadyExposed => "PROTO_ALREADY_EXPOSED",
            Self::StalePreview => "PROTO_STALE_PREVIEW",
            Self::ConsentRequired => "PROTO_CONSENT_REQUIRED",
            Self::Filler => "PROTO_FILLER",
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Format => "No se puede leer esta entrega",
            Self::Version => "Formato de otra versión",
            Self::Limit => "El archivo supera el límite admitido",
            Self::Profile => "No se pudo comprobar el perfil",
            Self::Signature => "No se pudo comprobar la entrega",
            Self::UnknownReceipt => "Falta la entrega inicial de este caso",
            Self::ReceiptConflict => "La referencia difiere de la que conservas",
            Self::CompareMismatch => "Los identificadores no coinciden. Confírmalo con la fuente",
            Self::RequestMismatch => "No hay una petición pendiente que corresponda a este mensaje",
            Self::AlreadyExposed => "Esa posición ya está autorizada en este expediente",
            Self::StalePreview => "Vuelve a revisar la selección",
            Self::ConsentRequired => "Confirma que todo el tramo quedará visible",
            Self::Filler => "Esa posición es de relleno: no hay ningún mensaje que compartir",
        })
    }
}
impl std::error::Error for Error {}

/// Expediente guardado que se restaura repitiendo toda su verificación.
#[derive(Clone, Copy)]
pub(crate) enum StoredCase {
    /// El de la fuente, con su clave privada.
    Emission,
    /// El del lector.
    Reading,
}

impl StoredCase {
    /// El estado guardado no supera de nuevo la verificación: señal de
    /// integridad, anotada una sola vez con el paso y con el componente del
    /// expediente que la detecta. Devuelve el mismo error.
    pub(crate) fn restore_failed(self, step: &'static str, error: Error) -> Error {
        match self {
            Self::Emission => tracing::error!(
                target: crate::source::LOG_TARGET,
                event_name = "case.restore_failed",
                error_code = error.code(),
                step,
                "El expediente de emisión guardado no supera la comprobación"
            ),
            Self::Reading => tracing::error!(
                target: crate::viewer::LOG_TARGET,
                event_name = "case.restore_failed",
                error_code = error.code(),
                step,
                "El expediente de lectura guardado no supera la comprobación"
            ),
        }
        error
    }
}
