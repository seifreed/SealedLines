//! Prueba dorada del contrato IPC, conjuntos cerrados: cada uno con todos sus
//! valores. La interfaz los declara como uniones literales con estas mismas
//! grafías, y sus pruebas las comparan con `golden/sets.json`, la dorada
//! compartida que aquí se afirma entrada a entrada (decisión 0030).
mod shared;

use sealedlines_app::demo::Stage;
use sealedlines_desktop::{
    Comparison, DateOrder, DemoPhase, DesktopMode, ImportReason, OperationKind, PreviousStatus,
    Profile, Purpose, RequestState, UiErrorKind, UiEvent, WipeScope,
};

fn token<T: serde::Serialize>(value: T) -> String {
    serde_json::to_string(&value).unwrap_or_default()
}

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

/// El conjunto `name` de la dorada compartida es exactamente `expected`.
fn assert_shared(name: &str, expected: &str) {
    let shared = shared::read(include_str!("golden/sets.json"));
    assert_eq!(shared.entry(name), &shared::value(expected), "{name}");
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
    assert_eq!(
        token([
            Comparison::Pending,
            Comparison::Matched,
            Comparison::Mismatch
        ]),
        r#"["pendiente","cotejado","discrepancia"]"#
    );
    assert_shared("comparison", r#"["pendiente","cotejado","discrepancia"]"#);
}

#[test]
fn ipc_golden_closed_set_of_request_states() {
    assert_eq!(
        token([
            RequestState::Satisfied,
            RequestState::Pending,
            RequestState::Cancelled
        ]),
        r#"["satisfecha","pendiente","cancelada"]"#
    );
    assert_shared("request_state", r#"["satisfecha","pendiente","cancelada"]"#);
}

#[test]
fn ipc_golden_closed_set_of_purposes() {
    assert_eq!(
        token([
            Purpose::Initial,
            Purpose::Grant,
            Purpose::Delivery,
            Purpose::Retry
        ]),
        r#"["initial","grant","delivery","retry"]"#
    );
    assert_shared(
        "preview_purpose",
        r#"["initial","grant","delivery","retry"]"#,
    );
}

#[test]
fn ipc_golden_closed_set_of_operation_kinds() {
    assert_eq!(
        token([
            OperationKind::Initial,
            OperationKind::Request,
            OperationKind::Grant
        ]),
        r#"["initial","request","grant"]"#
    );
    assert_shared("operation_kind", r#"["initial","request","grant"]"#);
}

#[test]
fn ipc_golden_closed_set_of_previous_statuses() {
    assert_eq!(
        token([
            PreviousStatus::Eligible,
            PreviousStatus::Start,
            PreviousStatus::Visible
        ]),
        r#"["eligible","start","visible"]"#
    );
    assert_shared("previous_status", r#"["eligible","start","visible"]"#);
}

// Los conjuntos cerrados de la importación y de la ayuda de un fallo.

#[test]
fn ipc_golden_closed_set_of_profiles() {
    assert_eq!(
        token([Profile::Android, Profile::Ios, Profile::Telegram]),
        r#"["android","ios","telegram"]"#
    );
    assert_shared("import_profile", r#"["android","ios","telegram"]"#);
}

#[test]
fn ipc_golden_closed_set_of_date_orders() {
    assert_eq!(
        token([
            DateOrder::DayMonth,
            DateOrder::MonthDay,
            DateOrder::YearFirst
        ]),
        r#"["day_month","month_day","year_first"]"#
    );
    assert_shared("date_order", r#"["day_month","month_day","year_first"]"#);
}

#[test]
fn ipc_golden_closed_set_of_import_reasons() {
    assert_eq!(
        token([
            ImportReason::Input,
            ImportReason::Encoding,
            ImportReason::Header,
            ImportReason::Json,
            ImportReason::Size,
            ImportReason::Count
        ]),
        r#"["input","encoding","header","json","size","count"]"#
    );
    assert_shared(
        "import_reason",
        r#"["input","encoding","header","json","size","count"]"#,
    );
}

/// Lee un conjunto cerrado que solo viaja hacia el núcleo.
fn read<T: serde::de::DeserializeOwned>(json: &str) -> Vec<T> {
    serde_json::from_str(json).unwrap_or_default()
}

// Los conjuntos cerrados que la interfaz envía: modo, alcance del pánico y
// clase de un fallo propio. Cada `match` sin comodín deja de compilar si el
// núcleo gana un valor que esta prueba no enumera.

#[test]
fn ipc_golden_closed_set_of_modes_the_interface_sends() {
    let modes = [DesktopMode::Source, DesktopMode::Viewer];
    assert_eq!(token(modes), r#"["source","viewer"]"#);
    assert!(read::<DesktopMode>(r#"["source","viewer"]"#) == modes);
    assert_shared("mode", r#"["source","viewer"]"#);
    for mode in modes {
        match mode {
            DesktopMode::Source | DesktopMode::Viewer => {}
        }
    }
}

#[test]
fn ipc_golden_closed_set_of_wipe_scopes_the_interface_sends() {
    let scopes = [WipeScope::Current, WipeScope::All];
    assert!(read::<WipeScope>(r#"["current","all"]"#) == scopes);
    assert_shared("wipe_scope", r#"["current","all"]"#);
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
    let spelled = r#"["render","unhandled_error","unhandled_rejection","ipc_rejected"]"#;
    assert_eq!(read::<UiErrorKind>(spelled), kinds);
    assert_shared("ui_error_kind", spelled);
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
    assert_eq!(
        token(events.map(UiEvent::name)),
        r#"["privacy-lock","privacy-cover","privacy-focus","vault-status"]"#
    );
    assert_shared(
        "core_event",
        r#"["privacy-lock","privacy-cover","privacy-focus","vault-status"]"#,
    );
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
    assert_eq!(
        token(stages.map(DemoPhase::from)),
        r#"["delivered","requested","granted"]"#
    );
    assert_shared("demo_phase", r#"["delivered","requested","granted"]"#);
    for stage in stages {
        match stage {
            Stage::Delivered | Stage::Requested | Stage::Granted => {}
        }
    }
}
