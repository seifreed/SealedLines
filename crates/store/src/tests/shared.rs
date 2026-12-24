//! Apoyo que comparten las pruebas del almacén, la coacción y los casos de
//! uso sobre disco: una sola copia de cada cosa.
use sealedlines_diagnostics::testing::capture as capture_all;
use serde_json::Value;

/// Carpeta temporal reservada a su usuario, como la que exige un almacén.
pub(crate) fn private_temp() -> tempfile::TempDir {
    let directory = tempfile::tempdir().unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(directory.path(), std::fs::Permissions::from_mode(0o700)).unwrap();
    }
    directory
}

/// Solo los eventos de este nivel (almacén, servicio y carpetas): otros
/// módulos del núcleo emiten los suyos y tienen sus propias pruebas.
pub(crate) fn capture<T>(run: impl FnOnce() -> T) -> (T, Vec<Value>) {
    let (result, mut events) = capture_all(run);
    events.retain(|e| matches!(e["component"].as_str(), Some("vault" | "app" | "privacy")));
    (result, events)
}

/// Todo evento lleva nombre y ninguno perdió un campo por no ser admitido.
pub(crate) fn assert_clean(events: &[Value]) {
    assert!(!events.is_empty());
    for event in events {
        assert!(
            event["event_name"].is_string(),
            "evento sin nombre: {event}"
        );
        assert!(!event.to_string().contains("[redacted]"), "{event}");
    }
}
