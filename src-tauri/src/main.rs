#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod camera;
mod lifecycle;
use sealedlines_protocol::desktop::{Action, Controller, Dialogs, Screen, View};
use std::{
    path::PathBuf,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};
use std::{process::ExitCode, sync::TryLockError};
use tauri::{Emitter, Manager};

/// Motivos por los que se revoca la sesión. Son identificadores fijos: lo único
/// que llega al registro sobre la causa de un bloqueo.
pub(crate) mod reason {
    pub const WINDOW_CLOSED: &str = "window_closed";
    pub const SUSPEND: &str = "suspend";
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    pub const SESSION_LOCK: &str = "session_lock";
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    pub const SESSION_INACTIVE: &str = "session_inactive";
    pub const MONITOR_LOST: &str = "monitor_lost";
    #[cfg_attr(target_os = "linux", allow(dead_code))]
    pub const POWER_MONITOR: &str = "power_monitor";
}

/// Qué ocurrió con el candado del controlador al revocar la sesión.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RevokeLock {
    /// El almacén quedó cerrado en el acto.
    Locked,
    /// Un fallo anterior envenenó el candado; el almacén se cerró igualmente.
    Recovered,
    /// Hay una operación en curso: cerrará el almacén al ver la marca `revoked`.
    Busy,
}

/// Cierra lo que protege `mutex` sin esperar. Un candado envenenado no impide
/// el cierre: si se omitiera, el almacén abierto seguiría en memoria.
fn lock_on_revoke<T>(mutex: &Mutex<T>, lock: impl FnOnce(&mut T)) -> RevokeLock {
    match mutex.try_lock() {
        Ok(mut guard) => {
            lock(&mut guard);
            RevokeLock::Locked
        }
        Err(TryLockError::Poisoned(poisoned)) => {
            lock(&mut poisoned.into_inner());
            RevokeLock::Recovered
        }
        Err(TryLockError::WouldBlock) => RevokeLock::Busy,
    }
}

fn log_revoke(reason: &'static str, outcome: RevokeLock) {
    tracing::info!(event_name = "session.revoked", reason, "Sesión revocada");
    if outcome == RevokeLock::Recovered {
        tracing::error!(
            event_name = "session.revoke_after_poison",
            reason,
            "Almacén cerrado tras un fallo anterior del controlador"
        );
    }
}

/// Avisa a la interfaz. Un aviso perdido no detiene nada: solo se anota el tipo.
fn notify<R: tauri::Runtime>(target: &impl Emitter<R>, kind: &'static str) {
    if target.emit(kind, ()).is_err() {
        emit_failed(kind);
    }
}

fn emit_failed(kind: &'static str) {
    tracing::debug!(
        event_name = "ipc.emit_failed",
        kind,
        "No se pudo avisar a la interfaz"
    );
}

struct Shared {
    controller: Mutex<Controller>,
    revoked: AtomicBool,
    monitor_ready: AtomicBool,
    /// El envenenamiento del controlador ya consta en el registro.
    poison_logged: AtomicBool,
    /// El núcleo tiene abierto el lector de códigos: única situación en la
    /// que la vista web puede recibir la cámara.
    reader_open: AtomicBool,
}
impl Shared {
    fn enforce_lock(&self) -> RevokeLock {
        self.reader_open.store(false, Ordering::SeqCst);
        self.revoked.store(true, Ordering::SeqCst);
        lock_on_revoke(&self.controller, Controller::lock)
    }
    fn revoke(&self, app: &tauri::AppHandle, reason: &'static str) {
        let outcome = self.enforce_lock();
        log_revoke(reason, outcome);
        notify(app, "privacy-lock");
    }
}
/// El candado envenenado no se recupera y la interfaz sondea cada segundo: el
/// error se anota una vez por proceso, aunque cada llamada siga rechazándose.
fn log_controller_poisoned(logged: &AtomicBool) {
    if !logged.swap(true, Ordering::SeqCst) {
        tracing::error!(
            event_name = "ipc.controller_poisoned",
            "Controlador inutilizable tras un fallo anterior"
        );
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

struct NativeDialogs {
    shared: Arc<Shared>,
}
impl Dialogs for NativeDialogs {
    fn open(&self, transcript: bool) -> Option<PathBuf> {
        let dialog = rfd::FileDialog::new().add_filter(
            if transcript {
                "Conversación exportada"
            } else {
                "Archivo SealedLines"
            },
            if transcript {
                &["txt", "json"]
            } else {
                &["slines"]
            },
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
    if !authorized(window.label(), "dispatch") {
        return Err("Ventana no autorizada".into());
    }
    let shared = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut controller = shared.controller.lock().map_err(|_| {
            log_controller_poisoned(&shared.poison_logged);
            "Reinicia la aplicación"
        })?;
        if shared.revoked.swap(false, Ordering::SeqCst) {
            controller.lock();
        }
        if matches!(action, Action::Unlock { .. }) && !shared.monitor_ready.load(Ordering::SeqCst) {
            tracing::warn!(
                event_name = "session.monitor_unavailable",
                "Apertura rechazada: no hay vigilancia de bloqueo del sistema"
            );
            return Err("No está disponible el control de bloqueo del sistema".into());
        }
        let view = controller.dispatch(
            action,
            &NativeDialogs {
                shared: shared.clone(),
            },
        );
        let view = if shared.revoked.swap(false, Ordering::SeqCst) {
            controller.lock();
            controller.view()
        } else {
            view
        };
        // La cámara sigue a la pantalla que decide el núcleo, no a la interfaz.
        shared
            .reader_open
            .store(reader_open(&view), Ordering::SeqCst);
        Ok(view)
    })
    .await
    .map_err(|_| {
        tracing::error!(
            event_name = "ipc.task_failed",
            "La operación terminó con un fallo no controlado"
        );
        "No se pudo completar la operación".to_owned()
    })?
}

/// El lector de códigos está en pantalla y el almacén sigue abierto.
fn reader_open(view: &View) -> bool {
    !view.locked && matches!(view.screen, Screen::Scan { .. })
}

/// Solo la ventana principal puede hablar con el núcleo.
fn authorized(label: &str, command: &'static str) -> bool {
    let allowed = label == "main";
    if !allowed {
        tracing::warn!(
            event_name = "ipc.unauthorized_window",
            command,
            "Llamada rechazada desde una ventana no autorizada"
        );
    }
    allowed
}

/// Clases de fallo que la interfaz puede notificar. La lista es cerrada y sin
/// campos: la vista web maneja cuerpos de mensajes y no debe poder escribir
/// texto libre en el registro.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
enum UiErrorKind {
    Render,
    UnhandledError,
    UnhandledRejection,
    IpcRejected,
}

fn log_ui_error(kind: UiErrorKind) {
    match kind {
        UiErrorKind::Render => tracing::error!(
            event_name = "ui.error",
            kind = "render",
            "Fallo en la interfaz"
        ),
        UiErrorKind::UnhandledError => tracing::error!(
            event_name = "ui.error",
            kind = "unhandled_error",
            "Fallo en la interfaz"
        ),
        UiErrorKind::UnhandledRejection => tracing::error!(
            event_name = "ui.error",
            kind = "unhandled_rejection",
            "Fallo en la interfaz"
        ),
        UiErrorKind::IpcRejected => tracing::warn!(
            event_name = "ui.error",
            kind = "ipc_rejected",
            "La interfaz recibió un rechazo del núcleo"
        ),
    }
}

#[tauri::command]
fn report_ui_error(kind: UiErrorKind, window: tauri::WebviewWindow) -> Result<(), String> {
    if !authorized(window.label(), "report_ui_error") {
        return Err("Ventana no autorizada".into());
    }
    log_ui_error(kind);
    Ok(())
}

fn main() -> ExitCode {
    // El guardián vive hasta el cierre: al soltarlo se vacía el registro en archivo.
    let guard = sealedlines_diagnostics::init(&sealedlines_diagnostics::Config::from_env());
    sealedlines_diagnostics::install_panic_hook();
    tracing::info!(
        event_name = "app.started",
        version = env!("CARGO_PKG_VERSION"),
        platform = platform().as_str(),
        "Aplicación iniciada"
    );
    let built = tauri::Builder::default()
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
        .invoke_handler(tauri::generate_handler![dispatch, report_ui_error])
        .on_permission_request(|webview, kind| {
            let open = webview.label() == "main"
                && webview
                    .try_state::<Arc<Shared>>()
                    .is_some_and(|shared| shared.reader_open.load(Ordering::SeqCst));
            camera::decide(kind, open)
        })
        .setup(|app| {
            let root = app.path().app_local_data_dir()?;
            let shared = Arc::new(Shared {
                controller: Mutex::new(Controller::new(root)),
                revoked: AtomicBool::new(false),
                monitor_ready: AtomicBool::new(false),
                poison_logged: AtomicBool::new(false),
                reader_open: AtomicBool::new(false),
            });
            app.manage(shared.clone());
            #[cfg(target_os = "linux")]
            if let Some(window) = app.get_webview_window("main") {
                camera::enable(&window);
            }
            lifecycle::start(app, shared.clone());
            let handle = app.handle().clone();
            std::thread::spawn(move || {
                // El bucle corre cada segundo: solo se registran los cambios de estado.
                #[cfg(any(target_os = "macos", target_os = "windows"))]
                let mut reading = true;
                let mut status_delivered = true;
                loop {
                    std::thread::sleep(Duration::from_secs(1));
                    #[cfg(any(target_os = "macos", target_os = "windows"))]
                    {
                        let power = handle.state::<rightkit_power::Power>();
                        let now_reading = power.is_reading();
                        if !now_reading {
                            shared.monitor_ready.store(false, Ordering::SeqCst);
                            if reading {
                                tracing::warn!(
                                    event_name = "session.monitor_lost",
                                    "Se perdió la vigilancia de sesión y energía"
                                );
                                shared.revoke(&handle, reason::MONITOR_LOST);
                            } else {
                                // Misma revocación que antes en cada vuelta, ya anotada.
                                shared.enforce_lock();
                                let _ = handle.emit("privacy-lock", ());
                            }
                        }
                        reading = now_reading;
                        for event in power.events() {
                            match event {
                                rightkit_power::Event::Suspending(ack) => {
                                    ack.done();
                                    tracing::debug!(
                                        event_name = "session.power_event_acknowledged",
                                        kind = "suspending",
                                        "Aviso del sistema atendido"
                                    );
                                }
                                rightkit_power::Event::EndingSession(ack) => {
                                    ack.done();
                                    tracing::debug!(
                                        event_name = "session.power_event_acknowledged",
                                        kind = "ending_session",
                                        "Aviso del sistema atendido"
                                    );
                                }
                                _ => {}
                            }
                        }
                    }
                    if let Ok(mut controller) = shared.controller.try_lock() {
                        let before = controller.view();
                        if before.locked {
                            let delivered = handle.emit("vault-status", ()).is_ok();
                            if !delivered && status_delivered {
                                emit_failed("vault-status");
                            }
                            status_delivered = delivered;
                        }
                    }
                }
            });
            Ok(())
        })
        .on_window_event(|window, event| {
            if matches!(event, tauri::WindowEvent::Focused(false)) {
                tracing::trace!(
                    event_name = "window.focus_changed",
                    state = "blurred",
                    "Ventana sin foco"
                );
                notify(window, "privacy-cover");
            }
            if matches!(event, tauri::WindowEvent::Focused(true)) {
                tracing::trace!(
                    event_name = "window.focus_changed",
                    state = "focused",
                    "Ventana con foco"
                );
                notify(window, "privacy-focus");
            }
            if matches!(
                event,
                tauri::WindowEvent::Destroyed | tauri::WindowEvent::CloseRequested { .. }
            ) {
                window
                    .state::<Arc<Shared>>()
                    .revoke(window.app_handle(), reason::WINDOW_CLOSED);
            }
        })
        .build(tauri::generate_context!());
    let app = match built {
        Ok(app) => app,
        Err(error) => {
            // Sin el texto del error: puede contener rutas del equipo.
            tracing::error!(
                event_name = "app.start_failed",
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
        tauri::RunEvent::ExitRequested { .. } => tracing::info!(
            event_name = "app.exiting",
            stage = "requested",
            "Cierre solicitado"
        ),
        tauri::RunEvent::Exit => {
            tracing::info!(
                event_name = "app.exiting",
                stage = "final",
                "Aplicación cerrada"
            );
            drop(guard.take());
        }
        _ => {}
    });
    ExitCode::SUCCESS
}

/// Sistema y arquitectura de compilación, como identificador corto.
fn platform() -> String {
    format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH)
}

#[cfg(test)]
mod tests {
    use super::*;
    use sealedlines_diagnostics::testing::{capture, named};
    use serde::Deserialize;
    use serde::de::IntoDeserializer;
    use serde::de::value::{Error, MapDeserializer};

    const SENTINEL: &str = "texto de una conversación";

    fn kind_from(text: &str) -> Result<UiErrorKind, Error> {
        UiErrorKind::deserialize(text.into_deserializer())
    }

    #[test]
    fn ui_error_kind_solo_admite_la_lista_cerrada() {
        assert_eq!(kind_from("render").unwrap(), UiErrorKind::Render);
        assert_eq!(
            kind_from("unhandled_error").unwrap(),
            UiErrorKind::UnhandledError
        );
        assert_eq!(
            kind_from("unhandled_rejection").unwrap(),
            UiErrorKind::UnhandledRejection
        );
        assert_eq!(kind_from("ipc_rejected").unwrap(), UiErrorKind::IpcRejected);
        for rejected in ["Render", "otro", "", SENTINEL, "render "] {
            assert!(kind_from(rejected).is_err(), "{rejected:?}");
        }
    }

    #[test]
    fn ui_error_kind_rechaza_campos_y_texto_libre() {
        let with_text = MapDeserializer::<_, Error>::new([("render", SENTINEL)].into_iter());
        assert!(UiErrorKind::deserialize(with_text).is_err());
        let with_fields = MapDeserializer::<_, Error>::new(
            [("kind", "render"), ("message", SENTINEL)].into_iter(),
        );
        assert!(UiErrorKind::deserialize(with_fields).is_err());
    }

    #[test]
    fn ui_error_registra_solo_el_tipo() {
        let ((), events) = capture(|| {
            log_ui_error(UiErrorKind::Render);
            log_ui_error(UiErrorKind::UnhandledError);
            log_ui_error(UiErrorKind::UnhandledRejection);
            log_ui_error(UiErrorKind::IpcRejected);
        });
        let reported = named(&events, "ui.error");
        let seen: Vec<_> = reported
            .iter()
            .map(|event| {
                (
                    event["kind"].as_str().unwrap(),
                    event["level"].as_str().unwrap(),
                )
            })
            .collect();
        assert_eq!(
            seen,
            [
                ("render", "ERROR"),
                ("unhandled_error", "ERROR"),
                ("unhandled_rejection", "ERROR"),
                ("ipc_rejected", "WARN"),
            ]
        );
        assert_eq!(events.len(), 4);
    }

    #[test]
    fn revocar_cierra_con_el_candado_libre() {
        let vault = Mutex::new(true);
        let (outcome, events) = capture(|| {
            let outcome = lock_on_revoke(&vault, |open| *open = false);
            log_revoke(reason::SUSPEND, outcome);
            outcome
        });
        assert_eq!(outcome, RevokeLock::Locked);
        assert!(!*vault.lock().unwrap());
        assert_eq!(named(&events, "session.revoked")[0]["reason"], "suspend");
        assert!(named(&events, "session.revoke_after_poison").is_empty());
    }

    #[test]
    fn revocar_cierra_aunque_el_candado_este_envenenado() {
        let vault = Arc::new(Mutex::new(true));
        let poisoner = vault.clone();
        let _ = std::thread::spawn(move || {
            let _guard = poisoner.lock().unwrap();
            // Sin mensaje: el fallo solo sirve para envenenar el candado.
            std::panic::resume_unwind(Box::new(()));
        })
        .join();
        assert!(vault.is_poisoned());
        let (outcome, events) = capture(|| {
            let outcome = lock_on_revoke(&vault, |open| *open = false);
            log_revoke(reason::WINDOW_CLOSED, outcome);
            outcome
        });
        assert_eq!(outcome, RevokeLock::Recovered);
        assert!(!*vault.lock().unwrap_or_else(|e| e.into_inner()));
        // El candado sigue envenenado: `dispatch` continúa pidiendo reiniciar.
        assert!(vault.is_poisoned());
        assert_eq!(named(&events, "session.revoked").len(), 1);
        let recovered = named(&events, "session.revoke_after_poison");
        assert_eq!(recovered.len(), 1);
        assert_eq!(recovered[0]["level"], "ERROR");
        assert_eq!(recovered[0]["reason"], "window_closed");
    }

    #[test]
    fn revocar_no_espera_a_una_operacion_en_curso() {
        let vault = Mutex::new(true);
        let held = vault.lock().unwrap();
        let (outcome, events) = capture(|| {
            let outcome = lock_on_revoke(&vault, |open| *open = false);
            log_revoke(reason::SESSION_LOCK, outcome);
            outcome
        });
        assert_eq!(outcome, RevokeLock::Busy);
        assert!(*held);
        assert_eq!(named(&events, "session.revoked").len(), 1);
        assert!(named(&events, "session.revoke_after_poison").is_empty());
    }

    #[test]
    fn revocar_cierra_un_controlador_real_envenenado() {
        let shared = Arc::new(Shared {
            controller: Mutex::new(Controller::new(std::env::temp_dir().join(format!(
                "sealedlines-prueba-{}",
                sealedlines_diagnostics::new_correlation_id()
            )))),
            revoked: AtomicBool::new(false),
            monitor_ready: AtomicBool::new(true),
            poison_logged: AtomicBool::new(false),
            reader_open: AtomicBool::new(false),
        });
        let poisoner = shared.clone();
        let _ = std::thread::spawn(move || {
            let _guard = poisoner.controller.lock().unwrap();
            std::panic::resume_unwind(Box::new(()));
        })
        .join();
        assert_eq!(shared.enforce_lock(), RevokeLock::Recovered);
        assert!(shared.revoked.load(Ordering::SeqCst));
        let mut controller = shared.controller.lock().unwrap_or_else(|e| e.into_inner());
        assert!(controller.view().locked);
    }

    #[test]
    fn la_camara_sigue_al_lector_del_nucleo_y_se_retira_al_revocar() {
        struct NoDialogs;
        impl Dialogs for NoDialogs {
            fn open(&self, _: bool) -> Option<PathBuf> {
                None
            }
            fn save(&self, _: &str) -> Option<PathBuf> {
                None
            }
        }
        let root = std::env::temp_dir().join(format!(
            "sealedlines-prueba-{}",
            sealedlines_diagnostics::new_correlation_id()
        ));
        let shared = Shared {
            controller: Mutex::new(Controller::new(root.clone())),
            revoked: AtomicBool::new(false),
            monitor_ready: AtomicBool::new(true),
            poison_logged: AtomicBool::new(false),
            reader_open: AtomicBool::new(false),
        };
        let mut controller = shared.controller.lock().unwrap();
        // Bloqueado, el lector no se abre y la cámara no se concede.
        let view = controller.dispatch(Action::ScanStart {}, &NoDialogs);
        assert!(view.error.is_some());
        assert!(!reader_open(&view));
        // Pantallas que no son el lector: sin cámara.
        assert!(!reader_open(
            &controller.dispatch(Action::Home {}, &NoDialogs)
        ));
        assert!(!reader_open(
            &controller.dispatch(Action::Demo {}, &NoDialogs)
        ));
        drop(controller);
        // La revocación retira el permiso aunque quedara concedido.
        shared.reader_open.store(true, Ordering::SeqCst);
        shared.enforce_lock();
        assert!(!shared.reader_open.load(Ordering::SeqCst));
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn el_controlador_envenenado_se_anota_una_sola_vez() {
        let shared = Shared {
            controller: Mutex::new(Controller::new(std::env::temp_dir().join(format!(
                "sealedlines-prueba-{}",
                sealedlines_diagnostics::new_correlation_id()
            )))),
            revoked: AtomicBool::new(false),
            monitor_ready: AtomicBool::new(true),
            poison_logged: AtomicBool::new(false),
            reader_open: AtomicBool::new(false),
        };
        // El sondeo de la interfaz repite la llamada cada segundo.
        let ((), events) = capture(|| {
            for _ in 0..120 {
                log_controller_poisoned(&shared.poison_logged);
            }
        });
        assert_eq!(events.len(), 1);
        assert_eq!(events[0]["event_name"], "ipc.controller_poisoned");
        assert_eq!(events[0]["level"], "ERROR");
        // Otro proceso (otro estado compartido) vuelve a anotarlo.
        let ((), events) = capture(|| log_controller_poisoned(&AtomicBool::new(false)));
        assert_eq!(named(&events, "ipc.controller_poisoned").len(), 1);
    }

    #[test]
    fn el_fallo_de_arranque_solo_deja_una_palabra_fija() {
        let private = "/Users/CENTINELA/secreto";
        let cases = [
            (
                tauri::Error::Io(std::io::Error::other(private.to_owned())),
                "io",
            ),
            (
                tauri::Error::CurrentDir(std::io::Error::other(private.to_owned())),
                "io",
            ),
            (tauri::Error::AssetNotFound(private.into()), "asset"),
            (
                tauri::Error::WindowLabelAlreadyExists(private.into()),
                "window",
            ),
            (
                tauri::Error::WebviewLabelAlreadyExists(private.into()),
                "webview",
            ),
            (
                tauri::Error::PluginInitialization(private.into(), private.into()),
                "plugin",
            ),
            (tauri::Error::NonUtf8Path(private.into()), "path"),
            (tauri::Error::FailedToReceiveMessage, "other"),
        ];
        for (error, token) in cases {
            assert_eq!(start_error_token(&error), token);
            let ((), events) = capture(|| {
                tracing::error!(
                    event_name = "app.start_failed",
                    error_type = start_error_token(&error),
                    "No se pudo iniciar SealedLines"
                );
            });
            assert_eq!(events[0]["error_type"], token);
            let text = serde_json_text(&events);
            assert!(!text.contains("CENTINELA") && !text.contains("[redacted]"));
        }
    }

    #[test]
    fn los_motivos_y_avisos_salen_sin_redactar() {
        let reasons = [
            reason::WINDOW_CLOSED,
            reason::SUSPEND,
            reason::SESSION_LOCK,
            reason::SESSION_INACTIVE,
            reason::MONITOR_LOST,
            reason::POWER_MONITOR,
        ];
        assert_eq!(
            reasons,
            [
                "window_closed",
                "suspend",
                "session_lock",
                "session_inactive",
                "monitor_lost",
                "power_monitor",
            ]
        );
        let ((), events) = capture(|| {
            for reason in reasons {
                log_revoke(reason, RevokeLock::Locked);
            }
            emit_failed("privacy-lock");
            emit_failed("vault-status");
            assert!(!authorized("otra", "dispatch"));
            assert!(!authorized("otra", "report_ui_error"));
            assert!(authorized("main", "dispatch"));
        });
        let logged: Vec<_> = named(&events, "session.revoked")
            .iter()
            .map(|event| event["reason"].as_str().unwrap().to_owned())
            .collect();
        assert_eq!(logged, reasons);
        let kinds: Vec<_> = named(&events, "ipc.emit_failed")
            .iter()
            .map(|event| event["kind"].clone())
            .collect();
        assert_eq!(kinds, ["privacy-lock", "vault-status"]);
        let refused = named(&events, "ipc.unauthorized_window");
        assert_eq!(refused.len(), 2);
        assert_eq!(refused[0]["level"], "WARN");
        assert_eq!(refused[1]["command"], "report_ui_error");
        let text = serde_json_text(&events);
        assert!(!text.contains("[redacted]"), "{text}");
        assert!(!text.contains("otra"));
        let ((), events) = capture(|| {
            tracing::info!(
                event_name = "app.started",
                version = env!("CARGO_PKG_VERSION"),
                platform = platform().as_str(),
                "Aplicación iniciada"
            );
        });
        assert_eq!(events[0]["platform"], platform().as_str());
        assert_eq!(events[0]["version"], env!("CARGO_PKG_VERSION"));
    }

    fn serde_json_text<T: std::fmt::Debug>(events: &[T]) -> String {
        format!("{events:?}")
    }
}
