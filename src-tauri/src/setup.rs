//! Construcción de la aplicación: registro de diagnóstico, estado compartido,
//! ventana, vigilancia de sesión y permisos de la vista web.
use crate::ipc::{self, MAIN_WINDOW, Shared, emit_failed, notify, reason};
use crate::{LOG_TARGET, camera, lifecycle};
use sealedlines_desktop::UiEvent;
use std::{process::ExitCode, sync::Arc, time::Duration};
use tauri::{Emitter, Manager};

/// Cada cuánto se comprueba la vigilancia de sesión y se refresca el estado.
const WATCH_INTERVAL: Duration = Duration::from_secs(1);
/// Puerto del servidor de desarrollo de la interfaz.
const DEV_SERVER_PORT: u16 = 1420;

/// Arranca la aplicación y devuelve el código de salida del proceso.
pub(crate) fn run() -> ExitCode {
    // El guardián vive hasta el cierre: al soltarlo se vacía el registro en archivo.
    let guard = sealedlines_diagnostics::init(&sealedlines_diagnostics::Config::from_env());
    sealedlines_diagnostics::install_panic_hook();
    tracing::info!(target: LOG_TARGET, event_name = "app.started",
        version = env!("CARGO_PKG_VERSION"),
        platform = platform().as_str(),
        "Aplicación iniciada"
    );
    let app = match build() {
        Ok(app) => app,
        Err(error) => {
            // Sin el texto del error: puede contener rutas del equipo.
            tracing::error!(target: LOG_TARGET, event_name = "app.start_failed",
                error_type = start_error_token(&error),
                "No se pudo iniciar SealedLines"
            );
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

fn build() -> tauri::Result<tauri::App> {
    tauri::Builder::default()
        .plugin(local_navigation())
        .invoke_handler(tauri::generate_handler![
            ipc::dispatch,
            ipc::report_ui_error
        ])
        .on_permission_request(|webview, kind| {
            let open = webview.label() == MAIN_WINDOW
                && webview
                    .try_state::<Arc<Shared>>()
                    .is_some_and(|shared| shared.reader_is_open());
            camera::decide(kind, open)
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
        .on_navigation(|_, url| {
            (url.scheme() == "tauri" && url.host_str() == Some("localhost"))
                || (url.scheme() == "http" && url.host_str() == Some("tauri.localhost"))
                || (cfg!(debug_assertions)
                    && url.host_str() == Some("127.0.0.1")
                    && url.port() == Some(DEV_SERVER_PORT))
        })
        .build()
}

/// Crea el estado compartido y arranca la vigilancia de sesión.
fn install(app: &mut tauri::App) -> tauri::Result<()> {
    let root = app.path().app_local_data_dir()?;
    // Sin carpeta de documentos el diálogo de guardar queda a criterio del
    // sistema: no es motivo para no arrancar.
    let exports = app.path().document_dir().ok();
    let shared = Arc::new(Shared::new(root, exports));
    app.manage(shared.clone());
    #[cfg(target_os = "linux")]
    if let Some(window) = app.get_webview_window(MAIN_WINDOW) {
        camera::enable(&window);
    }
    lifecycle::start(app, shared.clone());
    spawn_watchdog(app.handle().clone(), shared);
    Ok(())
}

/// Hilo que cada segundo comprueba la vigilancia de energía y recuerda a la
/// interfaz que el almacén está cerrado.
fn spawn_watchdog(handle: tauri::AppHandle, shared: Arc<Shared>) {
    std::thread::spawn(move || {
        // El bucle corre cada segundo: solo se registran los cambios de estado.
        #[cfg(any(target_os = "macos", target_os = "windows"))]
        let mut reading = true;
        let mut status_delivered = true;
        loop {
            std::thread::sleep(WATCH_INTERVAL);
            #[cfg(any(target_os = "macos", target_os = "windows"))]
            {
                reading = watch_power(&handle, &shared, reading);
            }
            status_delivered = announce_locked(&handle, &shared, status_delivered);
        }
    });
}

/// Revoca la sesión mientras el monitor de energía no esté leyendo y atiende
/// sus avisos. Devuelve si el monitor lee, para anotar solo el cambio.
#[cfg(any(target_os = "macos", target_os = "windows"))]
fn watch_power(handle: &tauri::AppHandle, shared: &Shared, was_reading: bool) -> bool {
    let power = handle.state::<rightkit_power::Power>();
    let reading = power.is_reading();
    if !reading {
        shared.set_monitor_ready(false);
        if was_reading {
            tracing::warn!(target: LOG_TARGET, event_name = "session.monitor_lost",
                "Se perdió la vigilancia de sesión y energía"
            );
            shared.revoke(handle, reason::MONITOR_LOST);
        } else {
            // Misma revocación que antes en cada vuelta, ya anotada. Sin
            // almacén abierto el núcleo no toca nada: el ejemplo ficticio,
            // que no usa ninguno, sigue en pantalla.
            shared.enforce_lock();
            let _ = handle.emit(UiEvent::PrivacyLock.name(), ());
        }
    }
    for event in power.events() {
        match event {
            rightkit_power::Event::Suspending(ack) => {
                ack.done();
                tracing::debug!(target: LOG_TARGET, event_name = "session.power_event_acknowledged",
                    kind = "suspending",
                    "Aviso del sistema atendido"
                );
            }
            rightkit_power::Event::EndingSession(ack) => {
                ack.done();
                tracing::debug!(target: LOG_TARGET, event_name = "session.power_event_acknowledged",
                    kind = "ending_session",
                    "Aviso del sistema atendido"
                );
            }
            _ => {}
        }
    }
    reading
}

/// Con el almacén cerrado y libre, pide a la interfaz que refresque el estado.
/// Devuelve si el último aviso llegó, para anotar solo el primer fallo.
fn announce_locked(handle: &tauri::AppHandle, shared: &Shared, was_delivered: bool) -> bool {
    if !shared.settle_when_free() {
        return was_delivered;
    }
    let delivered = handle.emit(UiEvent::VaultStatus.name(), ()).is_ok();
    if !delivered && was_delivered {
        emit_failed(UiEvent::VaultStatus.name());
    }
    delivered
}

fn on_window_event(window: &tauri::Window, event: &tauri::WindowEvent) {
    match event {
        tauri::WindowEvent::Focused(false) => {
            tracing::trace!(target: LOG_TARGET, event_name = "window.focus_changed",
                state = "blurred",
                "Ventana sin foco"
            );
            notify(window, UiEvent::PrivacyCover.name());
        }
        tauri::WindowEvent::Focused(true) => {
            tracing::trace!(target: LOG_TARGET, event_name = "window.focus_changed",
                state = "focused",
                "Ventana con foco"
            );
            notify(window, UiEvent::PrivacyFocus.name());
        }
        tauri::WindowEvent::Destroyed | tauri::WindowEvent::CloseRequested { .. } => {
            window
                .state::<Arc<Shared>>()
                .revoke(window.app_handle(), reason::WINDOW_CLOSED);
        }
        _ => {}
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
pub(crate) fn platform() -> String {
    format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH)
}

#[cfg(test)]
mod tests;
