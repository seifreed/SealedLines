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
mod written;

use sealedlines_desktop::{ImportWarning, Notice, Refusal, Rejection};

/// Lo que el núcleo escribe es la entrada `name` de la dorada compartida,
/// que es la única copia del texto esperado.
fn assert_golden<T: serde::Serialize>(name: &str, said: T) {
    let shared = shared::read(include_str!("golden/text.json"));
    assert_eq!(&written::written(said), shared.entry(name), "{name}");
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
const NOTICES: [Notice; 23] = [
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
    Notice::WipeUnfinished,
    Notice::DemoStarted,
    Notice::DemoOtherReceipt,
    Notice::DemoTampered,
    Notice::DemoGranted { position: 7 },
    Notice::DemoDenied { position: 7 },
];

#[test]
fn ipc_golden_notices() {
    assert_golden("notices", NOTICES.as_slice());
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
            | Notice::WipeUnfinished
            | Notice::DemoStarted
            | Notice::DemoOtherReceipt
            | Notice::DemoTampered
            | Notice::DemoGranted { .. }
            | Notice::DemoDenied { .. } => {}
        }
    }
}

/// Todos los motivos de fallo, con datos de muestra.
const REFUSALS: [Refusal; 73] = [
    Refusal::NoMode,
    Refusal::OtherMode,
    Refusal::UnlockFirst,
    Refusal::LockFirst,
    Refusal::NoImport,
    Refusal::NoDemo,
    Refusal::NoCase,
    Refusal::NoDraft,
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
    Refusal::ConfirmDelete,
    Refusal::MonitorUnavailable,
    Refusal::Directory,
    Refusal::PhrasePolicy {
        min_chars: 15,
        max_bytes: 512,
    },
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
    Refusal::FinishDraft,
    Refusal::DestinationTaken,
];

/// Cada motivo aparece aquí una vez y sin comodín: uno nuevo no compila
/// hasta que se añade, y con él a `REFUSALS` y a la interfaz.
fn enumerated(refusal: Refusal) {
    match refusal {
        Refusal::NoMode | Refusal::OtherMode | Refusal::UnlockFirst => {}
        Refusal::LockFirst | Refusal::NoImport | Refusal::NoDemo | Refusal::NoCase => {}
        Refusal::NoDraft | Refusal::NoCodes | Refusal::ReviewRange => {}
        Refusal::ReviewSelection | Refusal::ReviewDraft | Refusal::ReviewRequest => {}
        Refusal::ReviewDelivery | Refusal::WrongPreview | Refusal::ReopenScanner => {}
        Refusal::PageOutOfRange | Refusal::UnreadableFile | Refusal::OnlyRequests => {}
        Refusal::OnlyDeliveries | Refusal::RepeatPhrase | Refusal::ConfirmWipe => {}
        Refusal::Directory | Refusal::PhrasePolicy { .. } | Refusal::LabelTaken => {}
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
        Refusal::ConfirmDelete | Refusal::MonitorUnavailable => {}
        Refusal::FinishDraft | Refusal::DestinationTaken => {}
    }
}

#[test]
fn ipc_golden_refusals() {
    assert_golden("refusals", REFUSALS.as_slice());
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
    assert_golden("import_warnings", warnings);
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
    ];
    assert_golden("rejections", rejections);
    for rejection in rejections {
        match rejection {
            Rejection::UnauthorizedWindow
            | Rejection::TaskFailed
            | Rejection::ControllerPoisoned => {}
        }
    }
}
