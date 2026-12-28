//! Lo que el arranque deja en el registro, con las funciones que lo anotan
//! en producción, y la sesión que compone sobre los adaptadores reales.
use super::navigation::{DEV_SERVER_PORT, navigation_allowed};
use super::window::{WindowChange, window_change};
use super::*;
use crate::test_support::logged_json;
use sealedlines_diagnostics::testing::{capture, named};

/// Cada causa de un arranque fallido, con un texto privado dentro donde
/// cabe uno, y la palabra fija que le corresponde. `Runtime` no está: su
/// contenido es de `tauri-runtime`, que este paquete no declara, y sin una
/// ventana no hay forma de obtener uno.
fn start_failures() -> Vec<(tauri::Error, &'static str)> {
    use tauri::Error;
    let private = "/Users/CENTINELA/secreto";
    let io = || std::io::Error::other(private.to_owned());
    let boxed: Box<dyn std::error::Error> = private.into();
    let json = serde_json::from_str::<u8>(private).unwrap_err();
    vec![
        (Error::Setup(boxed.into()), "setup"),
        (Error::Json(json), "json"),
        (Error::Io(io()), "io"),
        (Error::CurrentDir(io()), "io"),
        (Error::AssetNotFound(private.into()), "asset"),
        (Error::WindowLabelAlreadyExists(private.into()), "window"),
        (Error::WindowNotFound, "window"),
        (Error::InvalidWindowHandle, "window"),
        (Error::WebviewLabelAlreadyExists(private.into()), "webview"),
        (Error::WebviewNotFound, "webview"),
        (Error::InvalidWebviewUrl("CENTINELA"), "webview"),
        (
            Error::PluginInitialization(private.into(), private.into()),
            "plugin",
        ),
        (Error::NonUtf8Path(private.into()), "path"),
        (Error::UnknownPath, "path"),
        (Error::NoParent, "path"),
        (Error::FailedToReceiveMessage, "other"),
    ]
}

#[test]
fn start_failure_leaves_only_a_fixed_word() {
    for (error, token) in start_failures() {
        assert_eq!(start_error_token(&error), token);
        let ((), events) = capture(|| log_start_failed(&error));
        let failed = named(&events, "app.start_failed");
        assert_eq!(failed.len(), 1);
        assert_eq!(failed[0]["error_type"], token);
        assert_eq!(failed[0]["level"], "ERROR");
        assert_eq!(failed[0]["component"], "sealedlines");
        let text = logged_json(&events);
        assert!(!text.contains("CENTINELA") && !text.contains("secreto"));
        assert!(!text.contains("[redacted]"), "{text}");
    }
}

/// El arranque anota versión y plataforma tal cual: son palabras fijas y no
/// hay nada que ocultar en ellas.
#[test]
fn start_notes_version_and_platform_unredacted() {
    let ((), events) = capture(log_started);
    let started = named(&events, "app.started");
    assert_eq!(started.len(), 1);
    // Sistema y arquitectura de los seis destinos para los que se compila.
    let platform = started[0]["platform"].as_str().unwrap();
    let known = [
        "macos-aarch64",
        "macos-x86_64",
        "linux-x86_64",
        "linux-aarch64",
        "windows-x86_64",
        "windows-aarch64",
    ];
    assert!(known.contains(&platform), "{platform}");
    assert_eq!(started[0]["version"], env!("CARGO_PKG_VERSION"));
    assert_eq!(started[0]["component"], "sealedlines");
    assert!(!logged_json(&events).contains("[redacted]"));
}

fn url(address: &str) -> tauri::Url {
    tauri::Url::parse(address).unwrap()
}

/// Direcciones de la propia aplicación empaquetada, en cada plataforma.
const OWN: [&str; 5] = [
    "tauri://localhost",
    "tauri://localhost/index.html",
    "http://tauri.localhost/",
    "http://tauri.localhost/index.html",
    "http://tauri.localhost/assets/app.js?v=1#inicio",
];
/// El servidor local de la interfaz, tal como lo declara `devUrl`.
const DEV_SERVER: [&str; 2] = ["http://127.0.0.1:1420", "http://127.0.0.1:1420/index.html"];
/// Lo que nunca se admite: la red, nombres que se parecen al propio, otro
/// esquema, otro puerto y los archivos del equipo.
const FOREIGN: [&str; 16] = [
    "https://tauri.localhost.ejemplo",
    "http://tauri.localhost.ejemplo/",
    "http://ejemplo.tauri.localhost/",
    "https://tauri.localhost/",
    "http://tauri.localhost:8080/",
    "tauri://localhost.ejemplo",
    "tauri://localhost:1420/",
    "tauri://ejemplo/",
    "http://localhost/",
    "http://localhost:1420/",
    "http://127.0.0.1/",
    "http://127.0.0.1:1421/",
    "https://127.0.0.1:1420/",
    "https://ejemplo.invalid/",
    "file:///etc/hosts",
    "data:text/html,ficticio",
];

/// Auditoría 9, B3: la vista web navega solo dentro de la aplicación.
#[test]
fn packaged_application_navigates_only_within_itself() {
    for own in OWN {
        assert!(navigation_allowed(&url(own), false), "{own}");
    }
    for refused in FOREIGN.iter().chain(&DEV_SERVER) {
        assert!(!navigation_allowed(&url(refused), false), "{refused}");
    }
}

/// Al desarrollar se añade el servidor local de la interfaz, y nada más.
#[test]
fn development_build_adds_only_the_local_interface_server() {
    for allowed in OWN.iter().chain(&DEV_SERVER) {
        assert!(navigation_allowed(&url(allowed), true), "{allowed}");
    }
    for refused in FOREIGN {
        assert!(!navigation_allowed(&url(refused), true), "{refused}");
    }
}

/// El puerto admitido al desarrollar es el que declara `tauri.conf.json`.
#[test]
fn development_port_is_the_one_the_configuration_declares() {
    let configuration = include_str!("../../tauri.conf.json");
    let declared = format!(r#""devUrl": "http://127.0.0.1:{DEV_SERVER_PORT}""#);
    assert!(configuration.contains(&declared));
}

/// Perder el foco tapa, recuperarlo destapa y destruir la ventana revoca.
/// Moverla o cambiarla de tamaño no pide nada. (La petición de cierre, que
/// revoca igual, lleva un objeto del sistema que una prueba no puede crear.)
#[test]
fn window_events_cover_uncover_and_revoke() {
    use tauri::WindowEvent;
    assert_eq!(
        window_change(&WindowEvent::Focused(false)),
        Some(WindowChange::Covered)
    );
    assert_eq!(
        window_change(&WindowEvent::Focused(true)),
        Some(WindowChange::Focused)
    );
    assert_eq!(
        window_change(&WindowEvent::Destroyed),
        Some(WindowChange::Closed)
    );
    let moved = WindowEvent::Moved(tauri::PhysicalPosition::new(0, 0));
    let resized = WindowEvent::Resized(tauri::PhysicalSize::new(1, 1));
    assert_eq!(window_change(&moved), None);
    assert_eq!(window_change(&resized), None);
}

/// La sesión recién compuesta arranca cerrada: sin almacén abierto, sin
/// cámara, sin vigilancia confirmada y sin haber creado nada en disco.
#[test]
fn composed_session_starts_locked_and_unwatched() {
    let (_temp, root) = crate::test_support::scratch();
    let exports = root.join("documentos");
    let shared = compose(root.clone(), Some(exports.clone()));
    assert!(!shared.monitor_is_ready());
    assert!(!shared.reader_is_open());
    assert!(shared.settle_when_free(), "almacén cerrado");
    assert_eq!(shared.exports(), Some(exports.as_path()));
    assert!(!root.exists());
}

/// Sin vigilancia confirmada el núcleo compuesto no abre ningún almacén: el
/// testigo que consulta es el mismo que la sesión enciende.
#[test]
fn composed_session_opens_no_store_until_the_watch_is_confirmed() {
    use crate::session::tests::{action, run_action, unlock_action};
    let (_temp, root) = crate::test_support::scratch();
    let shared = compose(root, None);
    let source = action(r#"{"type":"select_mode","mode":"source"}"#);
    run_action(&shared, source).unwrap();
    let refused = run_action(&shared, unlock_action()).unwrap();
    assert!(refused.locked);
    assert_eq!(refused.error_code, Some("UI_MONITOR"));
    shared.set_monitor_ready(true);
    assert!(!run_action(&shared, unlock_action()).unwrap().locked);
}
