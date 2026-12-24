//! Pruebas del almacén con SQLCipher real. Aquí queda lo que comparten; cada tema tiene su archivo.
use super::*;
use crate::test_support::TEST_LOCK;
use crate::tests::compose::ByStoredText as _;
use crate::tests::compose::save_raw_output;
use sealedlines_app::phrase::Phrase;
use sealedlines_app::ports::{CaseIndex as _, SourceStore as _, ViewerStore as _};
use sealedlines_app::{AppError, Confirmation};
use sealedlines_protocol::{Comparison, Decision, transcript::Confirmations};
use sealedlines_protocol::{
    SourceCase, ViewerCase,
    test_support::{SystemTimed as _, issue_v1},
};
use std::path::Path;
use zeroize::Zeroizing;
/// Aprobar una vista que no deja todo el tramo a la vista.
const APPROVE: Decision = Decision::Approve { confirm_all: false };
impl<M: Side> Vault<M> {
    /// Versión de SQLCipher que informa el motor.
    pub(crate) fn cipher_version(&self) -> String {
        self.connection
            .pragma_query_value(None, "cipher_version", |r| r.get(0))
            .unwrap_or_default()
    }
    /// Cierra el almacén y suelta el bloqueo de sesión.
    pub(crate) fn lock(self) {
        drop(self);
    }
}
fn private_temp() -> tempfile::TempDir {
    let directory = tempfile::tempdir().unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(directory.path(), std::fs::Permissions::from_mode(0o700)).unwrap();
    }
    directory
}
fn phrase() -> Phrase {
    phrase_of("frase sintética exclusiva de las pruebas")
}
/// Una frase que cumple la política, como las que entrega el caso de uso.
fn phrase_of(text: &str) -> Phrase {
    Phrase::new(Zeroizing::new(text.into())).unwrap()
}

fn frozen(rows: &[(&str, &str)]) -> Vec<sealedlines_protocol::FrozenLine> {
    rows.iter()
        .map(|(alias, text)| sealedlines_protocol::FrozenLine {
            alias: (*alias).into(),
            text: (*text).into(),
        })
        .collect()
}
fn user_version<M: Side>(vault: &Vault<M>) -> u32 {
    vault
        .connection
        .pragma_query_value(None, "user_version", |r| r.get::<_, u32>(0))
        .unwrap()
}

/// Almacén del lector recién creado con un expediente sintético guardado.
fn viewer_vault(path: &Path) -> (ViewerVault, ViewerCase) {
    let mut vault = ViewerVault::create(path, phrase()).unwrap();
    let viewer = synthetic_viewer();
    vault.save_viewer(&viewer, None).unwrap();
    (vault, viewer)
}
/// Cotejo guardado del expediente `id`.
fn stored_comparison(vault: &ViewerVault, id: &str) -> Comparison {
    vault.load_viewer(id).unwrap().comparison()
}
// --- Registro de diagnóstico ---

use sealedlines_diagnostics::testing::{capture as capture_all, named};
use serde_json::Value;

/// Solo los eventos de este nivel (almacén, servicio y carpetas): otros
/// módulos del núcleo emiten los suyos y tienen sus propias pruebas.
fn capture<T>(run: impl FnOnce() -> T) -> (T, Vec<Value>) {
    let (result, mut events) = capture_all(run);
    events.retain(|e| matches!(e["component"].as_str(), Some("vault" | "app" | "privacy")));
    (result, events)
}

/// Todo evento lleva nombre y ninguno perdió un campo por no ser admitido.
fn assert_clean(events: &[Value]) {
    assert!(!events.is_empty());
    for event in events {
        assert!(
            event["event_name"].is_string(),
            "evento sin nombre: {event}"
        );
        assert!(!event.to_string().contains("[redacted]"), "{event}");
    }
}
/// Solo avisos y errores, de cualquier componente.
fn loud(events: &[Value]) -> Vec<&Value> {
    events
        .iter()
        .filter(|e| e["level"] == "WARN" || e["level"] == "ERROR")
        .collect()
}
fn at_level(events: &[Value], level: &str) -> usize {
    events.iter().filter(|e| e["level"] == level).count()
}
fn synthetic_source() -> SourceCase {
    issue_v1(
        frozen(&[("A", "Uno ficticio"), ("B", "Dos ficticio")]),
        "Prueba".into(),
    )
    .unwrap()
}
fn synthetic_viewer() -> ViewerCase {
    let mut source = synthetic_source();
    let initial = source
        .decide_now(source.preview_initial_now(&[2]).unwrap(), APPROVE)
        .unwrap()
        .unwrap();
    ViewerCase::open(sealedlines_protocol::verify_initial(&initial).unwrap())
}

/// Directorio privado con un almacén de la fuente recién creado y abierto.
fn source_vault() -> (tempfile::TempDir, std::path::PathBuf, SourceVault) {
    let temp = private_temp();
    let path = temp.path().join("source.db");
    let vault = SourceVault::create(&path, phrase()).unwrap();
    (temp, path, vault)
}

mod create;
mod list;
mod migration;

mod log_migration;
mod log_open;
mod log_outbox;
mod log_refusals;
mod log_stored;
mod log_writes;
mod open;
mod persistence;
mod process_cut;
mod process_restart;
