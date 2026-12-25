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

/// Todos los valores de un conjunto cerrado, escritos una sola vez: la lista
/// que se compara con la dorada sale del mismo sitio que un `match` sin
/// comodín sobre el tipo. Si el núcleo gana un valor que aquí no se nombra,
/// esta prueba deja de compilar; no puede quedar en verde con uno de menos.
macro_rules! closed_set {
    ($type:ident: $($variant:ident),+ $(,)?) => {{
        let all = [$($type::$variant),+];
        for value in &all {
            match value {
                $($type::$variant)|+ => {}
            }
        }
        all
    }};
}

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
        closed_set!(Comparison: Pending, Matched, Mismatch),
    );
}

#[test]
fn ipc_golden_closed_set_of_request_states() {
    assert_shared(
        "request_state",
        closed_set!(RequestState: Satisfied, Pending, Cancelled),
    );
}

#[test]
fn ipc_golden_closed_set_of_purposes() {
    assert_shared(
        "preview_purpose",
        closed_set!(Purpose: Initial, Grant, Delivery, Retry),
    );
}

#[test]
fn ipc_golden_closed_set_of_operation_kinds() {
    assert_shared(
        "operation_kind",
        closed_set!(OperationKind: Initial, Request, Grant),
    );
}

#[test]
fn ipc_golden_closed_set_of_previous_statuses() {
    assert_shared(
        "previous_status",
        closed_set!(PreviousStatus: Eligible, Start, Visible),
    );
}

// Los conjuntos cerrados de la importación y de la ayuda de un fallo.

#[test]
fn ipc_golden_closed_set_of_profiles() {
    assert_shared(
        "import_profile",
        closed_set!(Profile: Android, Ios, Telegram),
    );
}

#[test]
fn ipc_golden_closed_set_of_date_orders() {
    assert_shared(
        "date_order",
        closed_set!(DateOrder: DayMonth, MonthDay, YearFirst),
    );
}

#[test]
fn ipc_golden_closed_set_of_import_reasons() {
    assert_shared(
        "import_reason",
        closed_set!(ImportReason: Input, Encoding, Header, Json, Size, Count),
    );
}

/// Lee como lo haría el núcleo el conjunto `name` de la dorada compartida:
/// los valores que la interfaz envía. Si alguno no se lee, la prueba falla.
fn read<T: serde::de::DeserializeOwned>(name: &str) -> Vec<T> {
    let shared = shared::read(include_str!("golden/sets.json"));
    let values = serde_json::from_value(shared.entry(name).clone());
    assert!(values.is_ok(), "{name}: el núcleo no lee algún valor");
    values.unwrap_or_default()
}

// Los conjuntos cerrados que la interfaz envía: modo, alcance del pánico y
// clase de un fallo propio.

#[test]
fn ipc_golden_closed_set_of_modes_the_interface_sends() {
    let modes = closed_set!(DesktopMode: Source, Viewer);
    assert!(read::<DesktopMode>("mode") == modes);
    assert_shared("mode", modes);
}

#[test]
fn ipc_golden_closed_set_of_wipe_scopes_the_interface_sends() {
    let scopes = closed_set!(WipeScope: Current, All);
    assert!(read::<WipeScope>("wipe_scope") == scopes);
}

#[test]
fn ipc_golden_closed_set_of_ui_error_kinds_the_interface_sends() {
    let kinds = closed_set!(
        UiErrorKind: Render,
        UnhandledError,
        UnhandledRejection,
        IpcRejected
    );
    assert_eq!(read::<UiErrorKind>("ui_error_kind"), kinds);
}

// Los avisos que el adaptador emite por su cuenta y las etapas del ejemplo,
// por número y por nombre, en el mismo orden.

#[test]
fn ipc_golden_closed_set_of_events_the_adapter_emits() {
    let events = closed_set!(
        UiEvent: PrivacyLock,
        PrivacyCover,
        PrivacyFocus,
        VaultStatus
    );
    assert_shared("core_event", events.map(UiEvent::name));
}

#[test]
fn ipc_golden_closed_set_of_demo_stages() {
    let stages = closed_set!(Stage: Delivered, Requested, Granted);
    assert_shared("demo_phase", stages.map(DemoPhase::from));
}
