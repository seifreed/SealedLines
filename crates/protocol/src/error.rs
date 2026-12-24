//! Error del protocolo: el motivo de un rechazo y su código estable. El
//! texto que lee la persona no vive aquí: lo redacta la interfaz.
use std::fmt;

/// Motivo por el que el dominio rechaza un documento o una operación.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    /// El documento no tiene la estructura del formato.
    Format,
    /// El documento es de una versión que este lector no implementa.
    Version,
    /// El documento supera un límite de tamaño.
    Limit,
    /// Lo que se comprueba incumple una regla del perfil: un documento
    /// cuyo contenido firmado y declarado no concuerdan.
    Profile,
    /// Lo que la persona preparó no sirve para emitir: el tramo, el rótulo
    /// del destinatario o la selección de mensajes.
    Draft,
    /// La emisión no pudo generarse o no superó su propia comprobación: un
    /// defecto del programa o del sistema, no de lo que la persona escribió.
    Internal,
    /// La firma no corresponde a la clave del expediente.
    Signature,
    /// No hay entrega inicial de ese recibo.
    UnknownReceipt,
    /// La entrega pertenece a otro recibo o a otra clave.
    ReceiptConflict,
    /// El identificador cotejado no es el del recibo.
    CompareMismatch,
    /// La petición o la ampliación no corresponden a lo pendiente.
    RequestMismatch,
    /// La posición ya está autorizada o a la vista.
    AlreadyExposed,
    /// La vista de consentimiento caducó o ya no es de este expediente.
    StalePreview,
    /// Falta confirmar que todo el tramo quedará visible.
    ConsentRequired,
    /// La posición pedida es relleno, sin mensaje.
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
            Self::Draft => "PROTO_DRAFT",
            Self::Internal => "PROTO_INTERNAL",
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

/// Se escribe como su código estable: el texto para la persona lo redacta
/// la interfaz en su idioma, a partir de la clave que le llega.
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.code())
    }
}
impl std::error::Error for Error {}
