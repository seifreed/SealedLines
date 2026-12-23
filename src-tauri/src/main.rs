#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod lifecycle;
use sealedlines_protocol::desktop::{Action, Controller, Dialogs, View};
use std::{
    path::PathBuf,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};
use tauri::{Emitter, Manager};

struct Shared {
    controller: Mutex<Controller>,
    revoked: AtomicBool,
    monitor_ready: AtomicBool,
}
impl Shared {
    fn revoke(&self, app: &tauri::AppHandle) {
        self.revoked.store(true, Ordering::SeqCst);
        if let Ok(mut controller) = self.controller.try_lock() {
            controller.lock();
        }
        let _ = app.emit("privacy-lock", ());
    }
}
struct NativeDialogs {
    shared: Arc<Shared>,
}
impl Dialogs for NativeDialogs {
    fn open(&self, transcript: bool) -> Option<PathBuf> {
        let dialog = rfd::FileDialog::new().add_filter(
            if transcript {
                "Conversación TXT"
            } else {
                "Archivo SealedLines"
            },
            if transcript { &["txt"] } else { &["slines"] },
        );
        let path = dialog.pick_file();
        if self.shared.revoked.load(Ordering::SeqCst) {
            None
        } else {
            path
        }
    }
    fn save(&self, name: &str) -> Option<PathBuf> {
        let path = rfd::FileDialog::new()
            .set_file_name(name)
            .add_filter("SealedLines", &["slines"])
            .save_file();
        if self.shared.revoked.load(Ordering::SeqCst) {
            None
        } else {
            path
        }
    }
}
#[tauri::command]
async fn dispatch(
    action: Action,
    state: tauri::State<'_, Arc<Shared>>,
    window: tauri::WebviewWindow,
) -> Result<View, String> {
    if window.label() != "main" {
        return Err("Ventana no autorizada".into());
    }
    let shared = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut controller = shared
            .controller
            .lock()
            .map_err(|_| "Reinicia la aplicación")?;
        if shared.revoked.swap(false, Ordering::SeqCst) {
            controller.lock();
        }
        if matches!(action, Action::Unlock { .. }) && !shared.monitor_ready.load(Ordering::SeqCst) {
            return Err("No está disponible el control de bloqueo del sistema".into());
        }
        let view = controller.dispatch(
            action,
            &NativeDialogs {
                shared: shared.clone(),
            },
        );
        if shared.revoked.swap(false, Ordering::SeqCst) {
            controller.lock();
            return Ok(controller.view());
        }
        Ok(view)
    })
    .await
    .map_err(|_| "No se pudo completar la operación".to_owned())?
}
fn main() {
    tauri::Builder::default()
        .plugin(
            tauri::plugin::Builder::<tauri::Wry>::new("local-navigation")
                .on_navigation(|_, url| {
                    (url.scheme() == "tauri" && url.host_str() == Some("localhost"))
                        || (url.scheme() == "http" && url.host_str() == Some("tauri.localhost"))
                        || (cfg!(debug_assertions)
                            && url.host_str() == Some("127.0.0.1")
                            && url.port() == Some(1420))
                })
                .build(),
        )
        .invoke_handler(tauri::generate_handler![dispatch])
        .setup(|app| {
            let root = app.path().app_local_data_dir()?;
            let shared = Arc::new(Shared {
                controller: Mutex::new(Controller::new(root)),
                revoked: AtomicBool::new(false),
                monitor_ready: AtomicBool::new(false),
            });
            app.manage(shared.clone());
            lifecycle::start(app, shared.clone());
            let handle = app.handle().clone();
            std::thread::spawn(move || {
                loop {
                    std::thread::sleep(Duration::from_secs(1));
                    #[cfg(any(target_os = "macos", target_os = "windows"))]
                    {
                        let power = handle.state::<rightkit_power::Power>();
                        if !power.is_reading() {
                            shared.monitor_ready.store(false, Ordering::SeqCst);
                            shared.revoke(&handle);
                        }
                        for event in power.events() {
                            if let rightkit_power::Event::Suspending(ack)
                            | rightkit_power::Event::EndingSession(ack) = event
                            {
                                ack.done();
                            }
                        }
                    }
                    if let Ok(mut controller) = shared.controller.try_lock() {
                        let before = controller.view();
                        if before.locked {
                            let _ = handle.emit("vault-status", ());
                        }
                    }
                }
            });
            Ok(())
        })
        .on_window_event(|window, event| {
            if matches!(event, tauri::WindowEvent::Focused(false)) {
                let _ = window.emit("privacy-cover", ());
            }
            if matches!(event, tauri::WindowEvent::Focused(true)) {
                let _ = window.emit("privacy-focus", ());
            }
            if matches!(
                event,
                tauri::WindowEvent::Destroyed | tauri::WindowEvent::CloseRequested { .. }
            ) {
                window.state::<Arc<Shared>>().revoke(window.app_handle());
            }
        })
        .run(tauri::generate_context!())
        .expect("No se pudo iniciar SealedLines");
}
