//! Prueba dorada de lo que el núcleo dice a la persona: cada aviso, cada
//! motivo de fallo, cada advertencia del importador y cada rechazo del
//! adaptador viajan como una clave estable, con sus datos si los tiene. La
//! interfaz declara las mismas claves en `ui/src/ipc/types.ts` y su catálogo
//! tiene un texto por cada una en cada idioma. Cada `match` sin comodín deja
//! de compilar si el núcleo gana una clave que esta prueba no enumera. Las
//! cuatro listas son además las entradas de `golden/text.json`, la dorada
//! compartida con la que las pruebas de la interfaz comparan sus claves
//! (decisión 0030).
mod shared;

use sealedlines_desktop::{ImportWarning, Notice, Refusal, Rejection};

fn token<T: serde::Serialize>(value: T) -> String {
    serde_json::to_string(&value).unwrap_or_default()
}

/// Lo que el núcleo escribe es `expected` y es la entrada `name` de la
/// dorada compartida.
fn assert_golden<T: serde::Serialize>(name: &str, said: T, expected: &str) {
    assert_eq!(token(said), expected);
    let shared = shared::read(include_str!("golden/text.json"));
    assert_eq!(shared.entry(name), &shared::value(expected), "{name}");
}

/// La dorada compartida no trae ninguna lista que el núcleo no escriba.
#[test]
fn ipc_golden_shared_texts_are_the_ones_asserted_here() {
    let shared = shared::read(include_str!("golden/text.json"));
    assert_eq!(
        shared.names(),
        ["import_warnings", "notices", "refusals", "rejections"]
    );
}

/// Todos los avisos de estado, con datos de muestra.
const NOTICES: [Notice; 22] = [
    Notice::Locked,
    Notice::VaultOpen,
    Notice::CaseRemoved,
    Notice::ExportCancelled,
    Notice::RequestDenied,
    Notice::FileWritten,
    Notice::FilePending,
    Notice::DeliveryVerified,
    Notice::GrantVerified { position: 7 },
    Notice::AlreadyVerified,
    Notice::CodesShown,
    Notice::CodesWithdrawn,
    Notice::ScanStarted,
    Notice::ScanCancelled,
    Notice::ScanDone,
    Notice::DuressSaved,
    Notice::DuressCleared,
    Notice::DemoStarted,
    Notice::DemoOtherReceipt,
    Notice::DemoTampered,
    Notice::DemoGranted { position: 7 },
    Notice::DemoDenied { position: 7 },
];

#[test]
fn ipc_golden_notices() {
    assert_golden(
        "notices",
        NOTICES.as_slice(),
        r#"[{"key":"locked"},{"key":"vault_open"},{"key":"case_removed"},{"key":"export_cancelled"},{"key":"request_denied"},{"key":"file_written"},{"key":"file_pending"},{"key":"delivery_verified"},{"key":"grant_verified","args":{"position":7}},{"key":"already_verified"},{"key":"codes_shown"},{"key":"codes_withdrawn"},{"key":"scan_started"},{"key":"scan_cancelled"},{"key":"scan_done"},{"key":"duress_saved"},{"key":"duress_cleared"},{"key":"demo_started"},{"key":"demo_other_receipt"},{"key":"demo_tampered"},{"key":"demo_granted","args":{"position":7}},{"key":"demo_denied","args":{"position":7}}]"#,
    );
    for value in NOTICES {
        match value {
            Notice::Locked
            | Notice::VaultOpen
            | Notice::CaseRemoved
            | Notice::ExportCancelled
            | Notice::RequestDenied
            | Notice::FileWritten
            | Notice::FilePending
            | Notice::DeliveryVerified
            | Notice::GrantVerified { .. }
            | Notice::AlreadyVerified
            | Notice::CodesShown
            | Notice::CodesWithdrawn
            | Notice::ScanStarted
            | Notice::ScanCancelled
            | Notice::ScanDone
            | Notice::DuressSaved
            | Notice::DuressCleared
            | Notice::DemoStarted
            | Notice::DemoOtherReceipt
            | Notice::DemoTampered
            | Notice::DemoGranted { .. }
            | Notice::DemoDenied { .. } => {}
        }
    }
}

/// Todos los motivos de fallo, con datos de muestra.
const REFUSALS: [Refusal; 72] = [
    Refusal::NoMode,
    Refusal::OtherMode,
    Refusal::UnlockFirst,
    Refusal::LockFirst,
    Refusal::NoImport,
    Refusal::NoDemo,
    Refusal::NoCase,
    Refusal::NoRange,
    Refusal::NoCodes,
    Refusal::ReviewRange,
    Refusal::ReviewSelection,
    Refusal::ReviewDraft,
    Refusal::LabelTaken,
    Refusal::ReviewRequest,
    Refusal::ReviewDelivery,
    Refusal::WrongPreview,
    Refusal::ReopenScanner,
    Refusal::PageOutOfRange,
    Refusal::UnreadableFile,
    Refusal::OnlyRequests,
    Refusal::OnlyDeliveries,
    Refusal::RepeatPhrase,
    Refusal::ConfirmWipe,
    Refusal::Directory,
    Refusal::PhrasePolicy {
        min_chars: 15,
        max_bytes: 512,
    },
    Refusal::DemoNoRequest,
    Refusal::DemoNoDelivery,
    Refusal::DemoPrepare,
    Refusal::DemoNotGranted,
    Refusal::DemoVerifier,
    Refusal::Format,
    Refusal::Version,
    Refusal::Limit,
    Refusal::Profile,
    Refusal::Internal,
    Refusal::Signature,
    Refusal::UnknownReceipt,
    Refusal::ReceiptConflict,
    Refusal::CompareMismatch,
    Refusal::RequestMismatch,
    Refusal::AlreadyExposed,
    Refusal::ConsentRequired,
    Refusal::Filler,
    Refusal::ImportInput,
    Refusal::ImportSize { max_mebibytes: 10 },
    Refusal::ImportEncoding,
    Refusal::ImportHeader,
    Refusal::ImportCount {
        max_records: 50_000,
    },
    Refusal::ImportRange { max_messages: 256 },
    Refusal::ImportBarrier,
    Refusal::ImportParticipants {
        max_participants: 26,
    },
    Refusal::ImportReview,
    Refusal::ImportDateOrder,
    Refusal::ImportJson,
    Refusal::CodesEmpty,
    Refusal::CodesTooLarge,
    Refusal::CodesFrame,
    Refusal::CodesVersion,
    Refusal::CodesForeign,
    Refusal::CodesDigest,
    Refusal::CodesImage,
    Refusal::VaultExists,
    Refusal::VaultUnopenable,
    Refusal::VaultEngine,
    Refusal::VaultMode,
    Refusal::VaultBusy,
    Refusal::VaultWrite,
    Refusal::VaultWipe,
    Refusal::VaultWipeResidue,
    Refusal::DuressCurrent,
    Refusal::DuressSame,
    Refusal::DuressWrite,
];

/// Cada motivo aparece aquí una vez y sin comodín: uno nuevo no compila
/// hasta que se añade, y con él a `REFUSALS` y a la interfaz.
fn enumerated(refusal: Refusal) {
    match refusal {
        Refusal::NoMode | Refusal::OtherMode | Refusal::UnlockFirst => {}
        Refusal::LockFirst | Refusal::NoImport | Refusal::NoDemo | Refusal::NoCase => {}
        Refusal::NoRange | Refusal::NoCodes | Refusal::ReviewRange => {}
        Refusal::ReviewSelection | Refusal::ReviewDraft | Refusal::ReviewRequest => {}
        Refusal::ReviewDelivery | Refusal::WrongPreview | Refusal::ReopenScanner => {}
        Refusal::PageOutOfRange | Refusal::UnreadableFile | Refusal::OnlyRequests => {}
        Refusal::OnlyDeliveries | Refusal::RepeatPhrase | Refusal::ConfirmWipe => {}
        Refusal::Directory | Refusal::PhrasePolicy { .. } | Refusal::LabelTaken => {}
        Refusal::DemoNoRequest | Refusal::DemoNoDelivery | Refusal::DemoPrepare => {}
        Refusal::DemoNotGranted | Refusal::DemoVerifier | Refusal::Format => {}
        Refusal::Version | Refusal::Limit | Refusal::Profile | Refusal::Internal => {}
        Refusal::Signature | Refusal::UnknownReceipt | Refusal::ReceiptConflict => {}
        Refusal::CompareMismatch | Refusal::RequestMismatch | Refusal::AlreadyExposed => {}
        Refusal::ConsentRequired | Refusal::Filler | Refusal::ImportInput => {}
        Refusal::ImportSize { .. } | Refusal::ImportEncoding | Refusal::ImportHeader => {}
        Refusal::ImportCount { .. } | Refusal::ImportRange { .. } => {}
        Refusal::ImportBarrier | Refusal::ImportParticipants { .. } => {}
        Refusal::ImportReview | Refusal::ImportDateOrder | Refusal::ImportJson => {}
        Refusal::CodesEmpty | Refusal::CodesTooLarge | Refusal::CodesFrame => {}
        Refusal::CodesVersion | Refusal::CodesForeign | Refusal::CodesDigest => {}
        Refusal::CodesImage | Refusal::VaultExists | Refusal::VaultUnopenable => {}
        Refusal::VaultEngine | Refusal::VaultMode | Refusal::VaultBusy => {}
        Refusal::VaultWrite | Refusal::VaultWipe | Refusal::VaultWipeResidue => {}
        Refusal::DuressCurrent | Refusal::DuressSame | Refusal::DuressWrite => {}
    }
}

#[test]
fn ipc_golden_refusals() {
    assert_golden(
        "refusals",
        REFUSALS.as_slice(),
        r#"[{"key":"no_mode"},{"key":"other_mode"},{"key":"unlock_first"},{"key":"lock_first"},{"key":"no_import"},{"key":"no_demo"},{"key":"no_case"},{"key":"no_range"},{"key":"no_codes"},{"key":"review_range"},{"key":"review_selection"},{"key":"review_draft"},{"key":"label_taken"},{"key":"review_request"},{"key":"review_delivery"},{"key":"wrong_preview"},{"key":"reopen_scanner"},{"key":"page_out_of_range"},{"key":"unreadable_file"},{"key":"only_requests"},{"key":"only_deliveries"},{"key":"repeat_phrase"},{"key":"confirm_wipe"},{"key":"directory"},{"key":"phrase_policy","args":{"min_chars":15,"max_bytes":512}},{"key":"demo_no_request"},{"key":"demo_no_delivery"},{"key":"demo_prepare"},{"key":"demo_not_granted"},{"key":"demo_verifier"},{"key":"format"},{"key":"version"},{"key":"limit"},{"key":"profile"},{"key":"internal"},{"key":"signature"},{"key":"unknown_receipt"},{"key":"receipt_conflict"},{"key":"compare_mismatch"},{"key":"request_mismatch"},{"key":"already_exposed"},{"key":"consent_required"},{"key":"filler"},{"key":"import_input"},{"key":"import_size","args":{"max_mebibytes":10}},{"key":"import_encoding"},{"key":"import_header"},{"key":"import_count","args":{"max_records":50000}},{"key":"import_range","args":{"max_messages":256}},{"key":"import_barrier"},{"key":"import_participants","args":{"max_participants":26}},{"key":"import_review"},{"key":"import_date_order"},{"key":"import_json"},{"key":"codes_empty"},{"key":"codes_too_large"},{"key":"codes_frame"},{"key":"codes_version"},{"key":"codes_foreign"},{"key":"codes_digest"},{"key":"codes_image"},{"key":"vault_exists"},{"key":"vault_unopenable"},{"key":"vault_engine"},{"key":"vault_mode"},{"key":"vault_busy"},{"key":"vault_write"},{"key":"vault_wipe"},{"key":"vault_wipe_residue"},{"key":"duress_current"},{"key":"duress_same"},{"key":"duress_write"}]"#,
    );
    REFUSALS.into_iter().for_each(enumerated);
}

/// Las advertencias del importador viajan como su clave, sin datos.
#[test]
fn ipc_golden_import_warnings() {
    let warnings = [
        ImportWarning::Continuation,
        ImportWarning::AmbiguousDate,
        ImportWarning::ClockBackwards,
        ImportWarning::Delimiters,
        ImportWarning::Invisible,
        ImportWarning::SimilarLabels,
        ImportWarning::Edited,
        ImportWarning::Forwarded,
    ];
    assert_golden(
        "import_warnings",
        warnings,
        r#"["continuation","ambiguous_date","clock_backwards","delimiters","invisible","similar_labels","edited","forwarded"]"#,
    );
    for warning in warnings {
        match warning {
            ImportWarning::Continuation
            | ImportWarning::AmbiguousDate
            | ImportWarning::ClockBackwards
            | ImportWarning::Delimiters
            | ImportWarning::Invisible
            | ImportWarning::SimilarLabels
            | ImportWarning::Edited
            | ImportWarning::Forwarded => {}
        }
    }
}

/// Los rechazos del adaptador, que no llegan al controlador.
#[test]
fn ipc_golden_rejections() {
    let rejections = [
        Rejection::UnauthorizedWindow,
        Rejection::TaskFailed,
        Rejection::ControllerPoisoned,
        Rejection::MonitorUnavailable,
    ];
    assert_golden(
        "rejections",
        rejections,
        r#"[{"key":"unauthorized_window"},{"key":"task_failed"},{"key":"controller_poisoned"},{"key":"monitor_unavailable"}]"#,
    );
    for rejection in rejections {
        match rejection {
            Rejection::UnauthorizedWindow
            | Rejection::TaskFailed
            | Rejection::ControllerPoisoned
            | Rejection::MonitorUnavailable => {}
        }
    }
}
