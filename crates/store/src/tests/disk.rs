//! Casos de uso sobre disco y almacén reales. Aquí queda lo que comparten; cada tema tiene su archivo.
use crate::tests::compose::ByStoredText as _;
use crate::{
    tests::compose::{
        accept_grant, accept_initial, commit_initial, decide_request, make_request, read_bounded,
        read_exchange, read_transcript, retry_export,
    },
    vault::{SourceVault, ViewerVault},
};
use sealedlines_app::phrase::Phrase;
use sealedlines_app::ports::{CaseIndex as _, SourceStore as _, ViewerStore as _};
use sealedlines_app::{AppError, ExportResult, Output, VaultError};
use sealedlines_protocol::{
    Decision, Error, ImportResult, SourceCase,
    test_support::{FormatVersion as _, ReceiptLayout as _, SystemTimed as _, issue_v1},
    transcript::{ImportError, ImportSession},
};
use std::path::{Path, PathBuf};
use zeroize::Zeroizing;
/// Aprobar una vista que no deja todo el tramo a la vista.
const APPROVE: Decision = Decision::Approve { confirm_all: false };
fn phrase() -> Phrase {
    leak_secret("frase exclusiva del ensayo de archivos")
}
fn directory() -> tempfile::TempDir {
    let directory = tempfile::tempdir().unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(directory.path(), std::fs::Permissions::from_mode(0o700)).unwrap();
    }
    directory
}
fn source() -> SourceCase {
    let mut session =
        ImportSession::parse(include_bytes!("../../../../examples/whatsapp/android.txt")).unwrap();
    let review = session.review_range(2, 4).unwrap();
    issue_v1(
        session
            .accept(&review, sealedlines_protocol::test_support::ALL_CONFIRMED)
            .unwrap(),
        "Destino ficticio".into(),
    )
    .unwrap()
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

/// Una frase que cumple la política, como las que entrega el caso de uso.
fn leak_secret(text: &str) -> Phrase {
    Phrase::new(Zeroizing::new(String::from(text))).unwrap()
}

/// Exportación sintética de iOS que leen las pruebas de entrada.
const IOS_EXPORT: &[u8] = include_bytes!("../../../../examples/whatsapp/ios.txt");

/// Deja la exportación de iOS en `conversation.TXT` dentro de `directory`.
fn ios_export(directory: &Path) -> PathBuf {
    let path = directory.join("conversation.TXT");
    std::fs::write(&path, IOS_EXPORT).unwrap();
    path
}

mod cancelled;
mod exchange;
mod input;
mod leaks;
mod log_exports;
mod log_reads;
mod padded;
mod vaults;
