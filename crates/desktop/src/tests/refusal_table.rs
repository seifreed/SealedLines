//! Lo que se dice a la persona y el código del diagnóstico de cada error que
//! llega al controlador. La clave es la que la interfaz redacta: se escribe
//! aquí a mano, no se deriva de la variante.
use super::*;
use crate::failure::Failure;
use sealedlines_app::{AppError, Confirmation, DuressError, Mode, VaultError, demo::DemoError};
use sealedlines_protocol::{Error, codes::CodeError};

/// Comprueba la clave del motivo, el código y el tema de ayuda de `error`.
fn said(error: impl Into<Failure> + std::fmt::Debug, key: &str, code: &str, help: Option<&str>) {
    let named = format!("{error:?}");
    let failure: Failure = error.into();
    let refusal = serde_json::to_value(failure.refusal).unwrap();
    assert_eq!(refusal["key"], key, "{named}");
    assert_eq!(failure.code, code, "{named}");
    let reason = failure.help.map(|help| serde_json::to_value(help).unwrap());
    let reason = reason.as_ref().map(|help| {
        assert_eq!(help["topic"], "import", "{named}");
        help["reason"].as_str().unwrap()
    });
    assert_eq!(reason, help, "{named}");
}

/// Cada error del dominio.
#[test]
fn refusal_of_protocol_errors() {
    said(Error::Format, "format", "PROTO_FORMAT", None);
    said(Error::Version, "version", "PROTO_VERSION", None);
    said(Error::Limit, "limit", "PROTO_LIMIT", None);
    said(Error::Profile, "profile", "PROTO_PROFILE", None);
    said(Error::Draft, "review_draft", "PROTO_DRAFT", None);
    said(Error::Internal, "internal", "PROTO_INTERNAL", None);
    said(Error::Signature, "signature", "PROTO_SIGNATURE", None);
    said(
        Error::UnknownReceipt,
        "unknown_receipt",
        "PROTO_UNKNOWN_RECEIPT",
        None,
    );
    said(
        Error::ReceiptConflict,
        "receipt_conflict",
        "PROTO_RECEIPT_CONFLICT",
        None,
    );
    said(
        Error::CompareMismatch,
        "compare_mismatch",
        "PROTO_COMPARE_MISMATCH",
        None,
    );
    said(
        Error::RequestMismatch,
        "request_mismatch",
        "PROTO_REQUEST_MISMATCH",
        None,
    );
    said(
        Error::AlreadyExposed,
        "already_exposed",
        "PROTO_ALREADY_EXPOSED",
        None,
    );
    said(
        Error::StalePreview,
        "review_selection",
        "PROTO_STALE_PREVIEW",
        None,
    );
    said(
        Error::ConsentRequired,
        "consent_required",
        "PROTO_CONSENT_REQUIRED",
        None,
    );
    said(Error::Filler, "filler", "PROTO_FILLER", None);
}

/// Cada error del almacén.
#[test]
fn refusal_of_vault_errors() {
    said(VaultError::Phrase, "phrase_policy", "VAULT_PHRASE", None);
    said(VaultError::Exists, "vault_exists", "VAULT_EXISTS", None);
    said(VaultError::Open, "vault_unopenable", "VAULT_OPEN", None);
    said(VaultError::Engine, "vault_engine", "VAULT_ENGINE", None);
    said(VaultError::Mode, "vault_mode", "VAULT_MODE", None);
    said(VaultError::Locked, "vault_busy", "VAULT_LOCKED", None);
    said(VaultError::Write, "vault_write", "VAULT_WRITE", None);
    said(VaultError::Wipe, "vault_wipe", "VAULT_WIPE", None);
    said(
        VaultError::WipeResidue,
        "vault_wipe_residue",
        "VAULT_WIPE_RESIDUE",
        None,
    );
}

/// Cada error de los códigos.
#[test]
fn refusal_of_code_errors() {
    said(CodeError::Empty, "codes_empty", "QR_EMPTY", None);
    said(CodeError::TooLarge, "codes_too_large", "QR_TOO_LARGE", None);
    said(CodeError::Frame, "codes_frame", "QR_FRAME", None);
    said(CodeError::Version, "codes_version", "QR_VERSION", None);
    said(CodeError::Foreign, "codes_foreign", "QR_FOREIGN", None);
    said(CodeError::Digest, "codes_digest", "QR_DIGEST", None);
    said(CodeError::Image, "codes_image", "QR_IMAGE", None);
}

/// Cada error del importador, con la ayuda de exportación solo si el archivo no se llegó a leer.
#[test]
fn refusal_of_import_errors() {
    said(
        ImportError::Input,
        "import_input",
        "IMP_INPUT",
        Some("input"),
    );
    said(
        ImportError::Encoding,
        "import_encoding",
        "IMP_ENCODING",
        Some("encoding"),
    );
    said(
        ImportError::Header,
        "import_header",
        "IMP_HEADER",
        Some("header"),
    );
    said(ImportError::Json, "import_json", "IMP_JSON", Some("json"));
    said(ImportError::Size, "import_size", "IMP_SIZE", Some("size"));
    said(
        ImportError::Count,
        "import_count",
        "IMP_COUNT",
        Some("count"),
    );
    said(ImportError::Range, "import_range", "IMP_RANGE", None);
    said(ImportError::Barrier, "import_barrier", "IMP_BARRIER", None);
    said(
        ImportError::Participants,
        "import_participants",
        "IMP_PARTICIPANTS",
        None,
    );
    said(ImportError::Review, "import_review", "IMP_REVIEW", None);
    said(
        ImportError::DateOrder,
        "import_date_order",
        "IMP_DATE_ORDER",
        None,
    );
}

/// Los errores de otras capas que llegan a través de los casos de uso
/// conservan su motivo, su código y su ayuda.
#[test]
fn refusal_of_errors_passed_on_by_the_use_cases() {
    said(
        AppError::Protocol(Error::Format),
        "format",
        "PROTO_FORMAT",
        None,
    );
    said(
        AppError::Vault(VaultError::Open),
        "vault_unopenable",
        "VAULT_OPEN",
        None,
    );
    said(
        AppError::Import(ImportError::Json),
        "import_json",
        "IMP_JSON",
        Some("json"),
    );
    said(
        AppError::Codes(CodeError::Frame),
        "codes_frame",
        "QR_FRAME",
        None,
    );
}

/// Cada rechazo que nace en los casos de uso.
#[test]
fn refusal_of_use_case_errors_of_their_own() {
    said(AppError::Input, "unreadable_file", "APP_INPUT", None);
    said(
        AppError::ExchangeKind(Mode::Source),
        "only_requests",
        "UI_EXCHANGE_KIND",
        None,
    );
    said(
        AppError::ExchangeKind(Mode::Viewer),
        "only_deliveries",
        "UI_EXCHANGE_KIND",
        None,
    );
    said(
        AppError::Unconfirmed(Confirmation::NewPhrase),
        "repeat_phrase",
        "UI_CONFIRMATION",
        None,
    );
    said(
        AppError::Unconfirmed(Confirmation::Wipe),
        "confirm_wipe",
        "UI_CONFIRMATION",
        None,
    );
    said(
        AppError::Unconfirmed(Confirmation::DeleteCase),
        "confirm_delete",
        "UI_CONFIRMATION",
        None,
    );
    said(AppError::LabelTaken, "label_taken", "UI_INPUT", None);
    said(AppError::NoImport, "no_import", "UI_STATE", None);
    said(AppError::NoReview, "review_range", "UI_STATE", None);
    said(AppError::NoDraft, "no_draft", "UI_STATE", None);
    said(
        AppError::PageOutOfRange,
        "page_out_of_range",
        "UI_INPUT",
        None,
    );
    said(AppError::ModeRequired, "no_mode", "UI_MODE", None);
    said(AppError::Directory, "directory", "UI_DIRECTORY", None);
    said(
        AppError::Unwatched,
        "monitor_unavailable",
        "UI_MONITOR",
        None,
    );
}

/// Cada error de la frase de coacción.
#[test]
fn refusal_of_duress_errors() {
    said(
        DuressError::Current,
        "duress_current",
        "DURESS_CURRENT",
        None,
    );
    said(DuressError::Phrase, "phrase_policy", "DURESS_PHRASE", None);
    said(DuressError::Same, "duress_same", "DURESS_SAME", None);
    said(DuressError::Write, "duress_write", "DURESS_WRITE", None);
}

/// Cada fallo del ejemplo ficticio.
#[test]
fn refusal_of_demo_errors() {
    said(
        DemoError::Protocol(Error::Signature),
        "signature",
        "PROTO_SIGNATURE",
        None,
    );
    said(DemoError::NotGranted, "demo_not_granted", "UI_STATE", None);
    said(
        DemoError::VerifierAccepted,
        "demo_verifier",
        "DEMO_VERIFIER",
        None,
    );
}

/// El rechazo por tamaño dice el límite en mebibytes enteros.
#[test]
fn refusal_of_an_oversized_conversation_says_the_limit_in_mebibytes() {
    let failure: Failure = ImportError::Size.into();
    let refusal = serde_json::to_value(failure.refusal).unwrap();
    assert_eq!(refusal["args"]["max_mebibytes"], 10);
}
