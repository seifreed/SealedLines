//! Construcción de la aplicación: registro de diagnóstico, composición de la
//! sesión sobre los adaptadores reales, ventana, vigilancia de sesión y
//! permisos de la vista web.
mod navigation;
mod window;

#[cfg(target_os = "linux")]
use crate::MAIN_WINDOW;
use crate::ipc;
use crate::session::Shared;
use crate::{LOG_TARGET, camera, lifecycle, watchdog};
use navigation::local_navigation;
use sealedlines_desktop::{Adapters, Controller, UiEvent, WatchFlag};
use sealedlines_qr::QrCodes;
use sealedlines_store::{DiskFiles, SystemClock, SystemEntropy, VaultGate};
use std::{path::PathBuf, process::ExitCode, sync::Arc};
use tauri::Manager;
use window::on_window_event;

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
