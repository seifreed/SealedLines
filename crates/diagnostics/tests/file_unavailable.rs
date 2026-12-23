//! Si el archivo de registro no puede abrirse, la aplicación continúa.

use sealedlines_diagnostics::{Config, init};

#[test]
fn un_directorio_inutilizable_no_impide_arrancar_ni_registrar() {
    let root = tempfile::tempdir().unwrap();
    let blocked = root.path().join("ocupado");
    std::fs::write(&blocked, "no es un directorio").unwrap();
    let config = Config {
        directory: Some(blocked.join("registro")),
        ..Config::default()
    };
    let guard = init(&config);
    tracing::error!(event_name = "x.y", "sigue funcionando");
    drop(guard);
    assert_eq!(
        std::fs::read_to_string(&blocked).unwrap(),
        "no es un directorio"
    );

    // Una segunda instalación tampoco falla: se conserva la primera.
    let again = init(&Config::default());
    tracing::info!(event_name = "x.z", "sin efecto adverso");
    drop(again);
}
