//! Prueba dorada del contrato IPC, conjuntos cerrados: cada uno con todos sus
//! valores. La interfaz los declara como uniones literales con estas mismas
//! grafías, y sus pruebas las comparan con `golden/sets.json`, la dorada
//! compartida que aquí se afirma entrada a entrada (decisión 0030).
mod shared;
mod written;

use sealedlines_app::demo::Stage;
use sealedlines_desktop::{
    Comparison, DateOrder, DemoPhase, DesktopMode, ImportReason, OperationKind, PreviousStatus,
    Profile, Purpose, RequestState, UiErrorKind, UiEvent, WipeScope,
};

/// Entradas de `golden/sets.json`, en orden alfabético.
const SHARED: [&str; 13] = [
    "comparison",
    "core_event",
    "date_order",
    "demo_phase",
    "import_profile",
    "import_reason",
    "mode",
    "operation_kind",
    "preview_purpose",
    "previous_status",
    "request_state",
    "ui_error_kind",
    "wipe_scope",
];

/// Lo que el núcleo escribe es el conjunto `name` de la dorada compartida,
/// que es la única copia de sus grafías.
fn assert_shared<T: serde::Serialize>(name: &str, said: T) {
    let shared = shared::read(include_str!("golden/sets.json"));
    assert_eq!(&written::written(said), shared.entry(name), "{name}");
}

/// La dorada compartida no trae ningún conjunto que el núcleo no defina.
#[test]
fn ipc_golden_shared_sets_are_the_ones_asserted_here() {
    let shared = shared::read(include_str!("golden/sets.json"));
    assert_eq!(shared.names(), SHARED);
}

// Los conjuntos cerrados de una proyección.

#[test]
fn ipc_golden_closed_set_of_comparisons() {
    assert_shared(
        "comparison",
        [
            Comparison::Pending,
            Comparison::Matched,
            Comparison::Mismatch,
        ],
    );
}

#[test]
fn ipc_golden_closed_set_of_request_states() {
    assert_shared(
        "request_state",
        [
            RequestState::Satisfied,
            RequestState::Pending,
            RequestState::Cancelled,
        ],
    );
}

#[test]
fn ipc_golden_closed_set_of_purposes() {
    assert_shared(
        "preview_purpose",
        [
            Purpose::Initial,
            Purpose::Grant,
            Purpose::Delivery,
            Purpose::Retry,
        ],
    );
}

#[test]
fn ipc_golden_closed_set_of_operation_kinds() {
    assert_shared(
        "operation_kind",
        [
            OperationKind::Initial,
            OperationKind::Request,
            OperationKind::Grant,
        ],
    );
}

#[test]
fn ipc_golden_closed_set_of_previous_statuses() {
    assert_shared(
        "previous_status",
        [
            PreviousStatus::Eligible,
            PreviousStatus::Start,
            PreviousStatus::Visible,
        ],
    );
}

// Los conjuntos cerrados de la importación y de la ayuda de un fallo.

#[test]
fn ipc_golden_closed_set_of_profiles() {
    assert_shared(
        "import_profile",
        [Profile::Android, Profile::Ios, Profile::Telegram],
    );
}

#[test]
fn ipc_golden_closed_set_of_date_orders() {
    assert_shared(
        "date_order",
        [
            DateOrder::DayMonth,
            DateOrder::MonthDay,
            DateOrder::YearFirst,
        ],
    );
}

#[test]
fn ipc_golden_closed_set_of_import_reasons() {
    assert_shared(
        "import_reason",
        [
            ImportReason::Input,
            ImportReason::Encoding,
            ImportReason::Header,
            ImportReason::Json,
            ImportReason::Size,
            ImportReason::Count,
        ],
    );
}

/// Lee como lo haría el núcleo el conjunto `name` de la dorada compartida:
/// los valores que la interfaz envía. Si alguno no se leyera, queda vacío.
fn read<T: serde::de::DeserializeOwned>(name: &str) -> Vec<T> {
    let shared = shared::read(include_str!("golden/sets.json"));
    serde_json::from_value(shared.entry(name).clone()).unwrap_or_default()
}

// Los conjuntos cerrados que la interfaz envía: modo, alcance del pánico y
// clase de un fallo propio. Cada `match` sin comodín deja de compilar si el
// núcleo gana un valor que esta prueba no enumera.

#[test]
fn ipc_golden_closed_set_of_modes_the_interface_sends() {
    let modes = [DesktopMode::Source, DesktopMode::Viewer];
    assert!(read::<DesktopMode>("mode") == modes);
    assert_shared("mode", modes);
    for mode in modes {
        match mode {
            DesktopMode::Source | DesktopMode::Viewer => {}
        }
    }
}

#[test]
fn ipc_golden_closed_set_of_wipe_scopes_the_interface_sends() {
    let scopes = [WipeScope::Current, WipeScope::All];
    assert!(read::<WipeScope>("wipe_scope") == scopes);
    for scope in scopes {
        match scope {
            WipeScope::Current | WipeScope::All => {}
        }
    }
}

#[test]
fn ipc_golden_closed_set_of_ui_error_kinds_the_interface_sends() {
    let kinds = [
        UiErrorKind::Render,
        UiErrorKind::UnhandledError,
        UiErrorKind::UnhandledRejection,
        UiErrorKind::IpcRejected,
    ];
    assert_eq!(read::<UiErrorKind>("ui_error_kind"), kinds);
    for kind in kinds {
        match kind {
            UiErrorKind::Render
            | UiErrorKind::UnhandledError
            | UiErrorKind::UnhandledRejection
            | UiErrorKind::IpcRejected => {}
        }
    }
}

// Los avisos que el adaptador emite por su cuenta y las etapas del ejemplo,
// por número y por nombre, en el mismo orden.

#[test]
fn ipc_golden_closed_set_of_events_the_adapter_emits() {
    let events = [
        UiEvent::PrivacyLock,
        UiEvent::PrivacyCover,
        UiEvent::PrivacyFocus,
        UiEvent::VaultStatus,
    ];
    assert_shared("core_event", events.map(UiEvent::name));
    for event in events {
        match event {
            UiEvent::PrivacyLock
            | UiEvent::PrivacyCover
            | UiEvent::PrivacyFocus
            | UiEvent::VaultStatus => {}
        }
    }
}

#[test]
fn ipc_golden_closed_set_of_demo_stages() {
    let stages = [Stage::Delivered, Stage::Requested, Stage::Granted];
    assert_shared("demo_phase", stages.map(DemoPhase::from));
    for stage in stages {
        match stage {
            Stage::Delivered | Stage::Requested | Stage::Granted => {}
        }
    }
}
