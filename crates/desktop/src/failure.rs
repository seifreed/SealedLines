//! Fallos de una acción: el motivo que se dice a la persona, como clave que
//! la interfaz redacta, y el código estable que sale en el diagnóstico.
use super::view::{Help, ImportReason, Refusal};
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

/// Fallo de una acción: `refusal` es lo que se dice a la persona y `code` el
/// código estable que sale en el diagnóstico. El motivo nunca se registra.
pub(super) struct Failure {
    /// Motivo para la persona.
    pub(super) refusal: Refusal,
    /// Código estable para el diagnóstico.
    pub(super) code: &'static str,
    /// Ayuda que la interfaz debe enseñar junto al motivo.
    pub(super) help: Option<Help>,
}

/// Fallo detectado en el propio controlador, con un código explícito.
pub(super) fn fail(code: &'static str, refusal: Refusal) -> Failure {
    Failure {
        refusal,
        code,
        help: None,
    }
}

impl From<sealedlines_protocol::Error> for Failure {
    fn from(error: sealedlines_protocol::Error) -> Self {
        use sealedlines_protocol::Error;
        let refusal = match error {
            Error::Format => Refusal::Format,
            Error::Version => Refusal::Version,
            Error::Limit => Refusal::Limit,
            Error::Profile => Refusal::Profile,
            Error::Draft => Refusal::ReviewDraft,
            Error::Internal => Refusal::Internal,
            Error::Signature => Refusal::Signature,
            Error::UnknownReceipt => Refusal::UnknownReceipt,
            Error::ReceiptConflict => Refusal::ReceiptConflict,
            Error::CompareMismatch => Refusal::CompareMismatch,
            Error::RequestMismatch => Refusal::RequestMismatch,
            Error::AlreadyExposed => Refusal::AlreadyExposed,
            Error::StalePreview => Refusal::ReviewSelection,
            Error::ConsentRequired => Refusal::ConsentRequired,
            Error::Filler => Refusal::Filler,
        };
        fail(error.code(), refusal)
    }
}
impl From<VaultError> for Failure {
    fn from(error: VaultError) -> Self {
        let refusal = match error {
            VaultError::Phrase => Refusal::PHRASE_POLICY,
            VaultError::Exists => Refusal::VaultExists,
            VaultError::Open => Refusal::VaultUnopenable,
            VaultError::Engine => Refusal::VaultEngine,
            VaultError::Mode => Refusal::VaultMode,
            VaultError::Locked => Refusal::VaultBusy,
            VaultError::Write => Refusal::VaultWrite,
            VaultError::Wipe => Refusal::VaultWipe,
            VaultError::WipeResidue => Refusal::VaultWipeResidue,
        };
        fail(error.code(), refusal)
    }
}
impl From<CodeError> for Failure {
    fn from(error: CodeError) -> Self {
        let refusal = match error {
            CodeError::Empty => Refusal::CodesEmpty,
            CodeError::TooLarge => Refusal::CodesTooLarge,
            CodeError::Frame => Refusal::CodesFrame,
            CodeError::Version => Refusal::CodesVersion,
            CodeError::Foreign => Refusal::CodesForeign,
            CodeError::Digest => Refusal::CodesDigest,
            CodeError::Image => Refusal::CodesImage,
        };
        fail(error.code(), refusal)
    }
}

/// Motivo de cada fallo del importador y, si el archivo no se llegó a leer,
/// la ayuda de exportación. Los de revisión no la llevan: la conversación ya
/// se leyó.
fn import_refusal(error: ImportError) -> (Refusal, Option<ImportReason>) {
    match error {
        ImportError::Input => (Refusal::ImportInput, Some(ImportReason::Input)),
        ImportError::Encoding => (Refusal::ImportEncoding, Some(ImportReason::Encoding)),
        ImportError::Header => (Refusal::ImportHeader, Some(ImportReason::Header)),
        ImportError::Json => (Refusal::ImportJson, Some(ImportReason::Json)),
        ImportError::Size => (Refusal::IMPORT_SIZE, Some(ImportReason::Size)),
        ImportError::Count => (Refusal::IMPORT_COUNT, Some(ImportReason::Count)),
        ImportError::Range => (Refusal::IMPORT_RANGE, None),
        ImportError::Barrier => (Refusal::ImportBarrier, None),
        ImportError::Participants => (Refusal::IMPORT_PARTICIPANTS, None),
        ImportError::Review => (Refusal::ImportReview, None),
        ImportError::DateOrder => (Refusal::ImportDateOrder, None),
    }
}
impl From<ImportError> for Failure {
    fn from(error: ImportError) -> Self {
        let (refusal, reason) = import_refusal(error);
        Self {
            refusal,
            code: error.code(),
            help: reason.map(|reason| Help::Import { reason }),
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
            AppError::Input => fail(INPUT_CODE, Refusal::UnreadableFile),
            AppError::ExchangeKind(Mode::Source) => fail(UI_EXCHANGE_KIND, Refusal::OnlyRequests),
            AppError::ExchangeKind(Mode::Viewer) => fail(UI_EXCHANGE_KIND, Refusal::OnlyDeliveries),
            AppError::Unconfirmed(Confirmation::NewPhrase) => {
                fail(UI_CONFIRMATION, Refusal::RepeatPhrase)
            }
            AppError::Unconfirmed(Confirmation::Wipe) => {
                fail(UI_CONFIRMATION, Refusal::ConfirmWipe)
            }
            // Código y motivo que este rechazo ha tenido siempre, de cuando
            // la regla vivía en el almacén.
            AppError::Unconfirmed(Confirmation::DeleteCase) => VaultError::Write.into(),
            AppError::LabelTaken => fail(UI_INPUT, Refusal::LabelTaken),
            AppError::NoImport => fail(UI_STATE, Refusal::NoImport),
            AppError::NoRange => fail(UI_STATE, Refusal::ReviewRange),
            AppError::NoDraft => fail(UI_STATE, Refusal::NoRange),
            AppError::PageOutOfRange => fail(UI_INPUT, Refusal::PageOutOfRange),
            AppError::ModeRequired => no_mode(),
            AppError::Directory => fail(UI_DIRECTORY, Refusal::Directory),
        }
    }
}

impl From<DuressError> for Failure {
    fn from(error: DuressError) -> Self {
        let refusal = match error {
            DuressError::Current => Refusal::DuressCurrent,
            DuressError::Phrase => Refusal::PHRASE_POLICY,
            DuressError::Same => Refusal::DuressSame,
            DuressError::Write => Refusal::DuressWrite,
        };
        fail(UI_INPUT, refusal)
    }
}

/// Fallos del ejemplo ficticio.
impl From<DemoError> for Failure {
    fn from(error: DemoError) -> Self {
        match error {
            DemoError::Protocol(error) => error.into(),
            DemoError::NoRequest => fail(DEMO_INTERNAL, Refusal::DemoNoRequest),
            DemoError::NoDelivery => fail(DEMO_INTERNAL, Refusal::DemoNoDelivery),
            DemoError::Encoding => fail(DEMO_INTERNAL, Refusal::DemoPrepare),
            DemoError::NotGranted => fail(UI_STATE, Refusal::DemoNotGranted),
            DemoError::VerifierAccepted => fail(DEMO_VERIFIER, Refusal::DemoVerifier),
        }
    }
}

pub(super) fn no_mode() -> Failure {
    fail(UI_MODE, Refusal::NoMode)
}
pub(super) fn no_demo() -> Failure {
    fail(UI_STATE, Refusal::NoDemo)
}
