//! Construcción de la aplicación: registro de diagnóstico, composición de la
//! sesión sobre los adaptadores reales, ventana, vigilancia de sesión y
//! permisos de la vista web.
#[cfg(target_os = "linux")]
use crate::MAIN_WINDOW;
use crate::ipc::{self, announce_lock, notify};
use crate::session::{Shared, reason};
use crate::{LOG_TARGET, camera, lifecycle, watchdog};
use sealedlines_desktop::{Adapters, Controller, UiEvent, WatchFlag};
use sealedlines_qr::QrCodes;
use sealedlines_store::{DiskFiles, SystemClock, SystemEntropy, VaultGate};
use std::{path::PathBuf, process::ExitCode, sync::Arc};
use tauri::{Manager, Url};

/// Puerto del servidor de desarrollo de la interfaz (`devUrl` de
/// `tauri.conf.json`).
const DEV_SERVER_PORT: u16 = 1420;

/// Arranca la aplicación y devuelve el código de salida del proceso.
pub(crate) fn run() -> ExitCode {
    // El guardián vive hasta el cierre: al soltarlo se vacía el registro en archivo.
    let guard = sealedlines_diagnostics::init(&sealedlines_diagnostics::Config::from_env());
    sealedlines_diagnostics::install_panic_hook();
    log_started();
    let app = match build() {
        Ok(app) => app,
        Err(error) => {
            log_start_failed(&error);
            drop(guard);
            return ExitCode::FAILURE;
        }
    };
    // En algunas plataformas el bucle de eventos termina el proceso sin volver
    // aquí, así que el registro se vacía al recibir la salida definitiva.
    let mut guard = Some(guard);
    app.run(move |_, event| match event {
        tauri::RunEvent::ExitRequested { .. } => {
            tracing::info!(target: LOG_TARGET, event_name = "app.exiting",
                stage = "requested",
                "Cierre solicitado"
            )
        }
        tauri::RunEvent::Exit => {
            tracing::info!(target: LOG_TARGET, event_name = "app.exiting",
                stage = "final",
                "Aplicación cerrada"
            );
            drop(guard.take());
        }
        _ => {}
    });
    ExitCode::SUCCESS
}

/// Constancia del arranque: versión y plataforma, que son palabras fijas.
fn log_started() {
    tracing::info!(target: LOG_TARGET, event_name = "app.started",
        version = env!("CARGO_PKG_VERSION"),
        platform = platform().as_str(),
        "Aplicación iniciada"
    );
}

/// Constancia de un arranque fallido. Sin el texto del error, que puede
/// contener rutas del equipo: solo la palabra fija de su causa.
fn log_start_failed(error: &tauri::Error) {
    tracing::error!(target: LOG_TARGET, event_name = "app.start_failed",
        error_type = start_error_token(error),
        "No se pudo iniciar SealedLines"
    );
}

fn build() -> tauri::Result<tauri::App> {
    tauri::Builder::default()
        .plugin(local_navigation())
        .invoke_handler(tauri::generate_handler![
            ipc::dispatch,
            ipc::report_ui_error
        ])
        .on_permission_request(|webview, kind| {
            let reader = webview
                .try_state::<Arc<Shared>>()
                .map(|shared| shared.reader_is_open());
            camera::decide(kind, camera::reader_is_shown(webview.label(), reader))
        })
        .setup(|app| {
            install(app)?;
            Ok(())
        })
        .on_window_event(on_window_event)
        .build(tauri::generate_context!())
}

/// La vista web solo navega dentro de la propia aplicación (y, al
/// desarrollar, al servidor local de la interfaz).
fn local_navigation() -> tauri::plugin::TauriPlugin<tauri::Wry> {
    tauri::plugin::Builder::<tauri::Wry>::new("local-navigation")
        .on_navigation(|_, url| navigation_allowed(url, cfg!(debug_assertions)))
        .build()
}

/// Direcciones a las que puede navegar la vista web: el origen con el que
/// Tauri sirve la interfaz empaquetada (`tauri://localhost` en macOS y
/// Linux, `http://tauri.localhost` en Windows) y, solo en una compilación de
/// desarrollo (`development`), el servidor local de la interfaz. El origen
/// se compara entero: esquema, nombre exacto y puerto. Todo lo demás, sea
/// la red o un archivo del equipo, se rechaza.
fn navigation_allowed(url: &Url, development: bool) -> bool {
    match (url.scheme(), url.host_str(), url.port()) {
        ("tauri", Some("localhost"), None) | ("http", Some("tauri.localhost"), None) => true,
        ("http", Some("127.0.0.1"), Some(DEV_SERVER_PORT)) => development,
        _ => false,
    }
}

/// Compone la sesión sobre los adaptadores reales: almacenes cifrados bajo
/// `root`, archivos en disco, reloj y azar del sistema, códigos QR y el
/// testigo de la vigilancia de sesión, que comparten el núcleo, que lo
/// consulta antes de abrir un almacén, y la sesión, que lo enciende y lo
/// apaga. Arranca con el almacén cerrado y sin vigilancia confirmada.
/// `exports` es la carpeta que propone el diálogo de guardar una salida.
pub(crate) fn compose(root: PathBuf, exports: Option<PathBuf>) -> Shared {
    let watch = WatchFlag::default();
    let controller = Controller::new(Adapters {
        vaults: Box::new(VaultGate::new(root)),
        watch: Box::new(watch.clone()),
        files: Box::new(DiskFiles),
        clock: Box::new(SystemClock),
        entropy: Box::new(SystemEntropy),
        codes: Box::new(QrCodes),
    });
    Shared::over(controller, watch, exports)
}

/// Crea el estado compartido y arranca la vigilancia de sesión.
fn install(app: &mut tauri::App) -> tauri::Result<()> {
    let root = app.path().app_local_data_dir()?;
    // Sin carpeta de documentos el diálogo de guardar queda a criterio del
    // sistema: no es motivo para no arrancar.
    let exports = app.path().document_dir().ok();
    let shared = Arc::new(compose(root, exports));
    app.manage(shared.clone());
    #[cfg(target_os = "linux")]
    if let Some(window) = app.get_webview_window(MAIN_WINDOW) {
        camera::enable(&window);
    }
    lifecycle::start(app, shared.clone());
    watchdog::spawn(app.handle().clone(), shared);
    Ok(())
}

/// Lo que un cambio de la ventana pide hacer.
#[derive(Debug, PartialEq, Eq)]
enum WindowChange {
    /// Perdió el foco: la interfaz tapa lo que enseña.
    Covered,
    /// Recuperó el foco.
    Focused,
    /// Se cierra o se destruyó: la sesión se revoca.
    Closed,
}

/// Qué pide un evento de la ventana, si pide algo. Cerrarla revoca la
/// sesión dos veces, al pedirse el cierre y al destruirse; la segunda no
/// encuentra nada abierto.
fn window_change(event: &tauri::WindowEvent) -> Option<WindowChange> {
    match event {
        tauri::WindowEvent::Focused(false) => Some(WindowChange::Covered),
        tauri::WindowEvent::Focused(true) => Some(WindowChange::Focused),
        tauri::WindowEvent::Destroyed | tauri::WindowEvent::CloseRequested { .. } => {
            Some(WindowChange::Closed)
        }
        _ => None,
    }
}

fn on_window_event(window: &tauri::Window, event: &tauri::WindowEvent) {
    match window_change(event) {
        Some(WindowChange::Covered) => {
            tracing::trace!(target: LOG_TARGET, event_name = "window.focus_changed",
                state = "blurred",
                "Ventana sin foco"
            );
            notify(window, UiEvent::PrivacyCover.name());
        }
        Some(WindowChange::Focused) => {
            tracing::trace!(target: LOG_TARGET, event_name = "window.focus_changed",
                state = "focused",
                "Ventana con foco"
            );
            notify(window, UiEvent::PrivacyFocus.name());
        }
        Some(WindowChange::Closed) => {
            window
                .state::<Arc<Shared>>()
                .revoke(reason::WINDOW_CLOSED, || announce_lock(window.app_handle()));
        }
        None => {}
    }
}

/// Causa del fallo de arranque como palabra fija. Nunca el texto del error:
/// varias variantes llevan rutas del equipo o mensajes de terceros.
fn start_error_token(error: &tauri::Error) -> &'static str {
    use tauri::Error;
    match error {
        Error::Setup(_) => "setup",
        Error::Runtime(_) => "runtime",
        Error::WindowLabelAlreadyExists(_) | Error::WindowNotFound | Error::InvalidWindowHandle => {
            "window"
        }
        Error::WebviewLabelAlreadyExists(_)
        | Error::WebviewNotFound
        | Error::InvalidWebviewUrl(_) => "webview",
        Error::Io(_) | Error::CurrentDir(_) => "io",
        Error::AssetNotFound(_) => "asset",
        Error::PluginInitialization(..) => "plugin",
        Error::Json(_) => "json",
        Error::UnknownPath | Error::NoParent | Error::NonUtf8Path(_) => "path",
        _ => "other",
    }
}

/// Sistema y arquitectura de compilación, como identificador corto.
fn platform() -> String {
    format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH)
}

#[cfg(test)]
mod tests;
