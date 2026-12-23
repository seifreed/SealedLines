//! Frontera con la vista web: los dos comandos que admite el núcleo, quién
//! puede llamarlos y cómo se revoca la sesión mientras hay una llamada en curso.
use sealedlines_desktop::{Action, Adapters, Controller, Dialogs, FileKind, Screen, View};
use sealedlines_store::{DiskFiles, SystemClock, VaultGate};
use std::{
    path::PathBuf,
    sync::{
        Arc, Mutex, TryLockError,
        atomic::{AtomicBool, Ordering},
    },
};
use tauri::Emitter;

use crate::LOG_TARGET;

/// Única ventana que puede hablar con el núcleo y recibir la cámara.
pub(crate) const MAIN_WINDOW: &str = "main";

/// Por qué el adaptador rechaza una llamada antes de que llegue al núcleo.
/// La interfaz la recibe como su texto, igual que antes de tener tipo.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Rejection {
    /// La llamada viene de una ventana que no es la principal.
    UnauthorizedWindow,
    /// La tarea que ejecutaba la acción terminó con un fallo no controlado.
    TaskFailed,
    /// El controlador quedó inservible tras un fallo anterior.
    ControllerPoisoned,
    /// No hay vigilancia de bloqueo del sistema: no se abre ningún almacén.
    MonitorUnavailable,
}
impl Rejection {
    /// Texto que ve la persona.
    fn message(self) -> &'static str {
        match self {
            Self::UnauthorizedWindow => "Ventana no autorizada",
            Self::TaskFailed => "No se pudo completar la operación",
            Self::ControllerPoisoned => "Reinicia la aplicación",
            Self::MonitorUnavailable => "No está disponible el control de bloqueo del sistema",
        }
    }
}
impl serde::Serialize for Rejection {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.message())
    }
}

/// Avisos que el adaptador envía a la interfaz. Nunca llevan datos.
pub(crate) mod ui_event {
    pub(crate) const PRIVACY_LOCK: &str = "privacy-lock";
    pub(crate) const PRIVACY_COVER: &str = "privacy-cover";
    pub(crate) const PRIVACY_FOCUS: &str = "privacy-focus";
    pub(crate) const VAULT_STATUS: &str = "vault-status";
}

/// Motivos por los que se revoca la sesión. Son identificadores fijos: lo único
/// que llega al registro sobre la causa de un bloqueo.
pub(crate) mod reason {
    pub(crate) const WINDOW_CLOSED: &str = "window_closed";
    pub(crate) const SUSPEND: &str = "suspend";
    /// Solo logind (Linux) distingue el bloqueo de sesión.
    #[cfg(any(target_os = "linux", test))]
    pub(crate) const SESSION_LOCK: &str = "session_lock";
    /// Solo logind (Linux) avisa de que la sesión deja de estar activa.
    #[cfg(any(target_os = "linux", test))]
    pub(crate) const SESSION_INACTIVE: &str = "session_inactive";
    pub(crate) const MONITOR_LOST: &str = "monitor_lost";
    /// Aviso genérico del monitor de energía de macOS y Windows.
    #[cfg(any(target_os = "macos", target_os = "windows", test))]
    pub(crate) const POWER_MONITOR: &str = "power_monitor";
}

/// Qué ocurrió con el candado del controlador al revocar la sesión.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RevokeLock {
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
    tracing::info!(target: LOG_TARGET, event_name = "session.revoked", reason, "Sesión revocada");
    if outcome == RevokeLock::Recovered {
        tracing::error!(target: LOG_TARGET, event_name = "session.revoke_after_poison",
            reason,
            "Almacén cerrado tras un fallo anterior del controlador"
        );
    }
}

/// Avisa a la interfaz. Un aviso perdido no detiene nada: solo se anota el tipo.
pub(crate) fn notify<R: tauri::Runtime>(target: &impl Emitter<R>, kind: &'static str) {
    if target.emit(kind, ()).is_err() {
        emit_failed(kind);
    }
}

pub(crate) fn emit_failed(kind: &'static str) {
    tracing::debug!(target: LOG_TARGET, event_name = "ipc.emit_failed",
        kind,
        "No se pudo avisar a la interfaz"
    );
}

/// Controlador del núcleo sobre los adaptadores reales: almacenes cifrados
/// bajo `root`, archivos en disco y reloj del sistema.
pub(crate) fn controller(root: PathBuf) -> Controller {
    Controller::new(Adapters {
        gate: Box::new(VaultGate::new(root)),
        files: Box::new(DiskFiles),
        clock: Box::new(SystemClock),
    })
}

/// Estado que comparten los comandos, la vigilancia de sesión y la ventana.
pub(crate) struct Shared {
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
    /// Estado inicial: almacén cerrado y sin vigilancia de sesión confirmada.
    pub(crate) fn new(root: PathBuf) -> Self {
        Self {
            controller: Mutex::new(controller(root)),
            revoked: AtomicBool::new(false),
            monitor_ready: AtomicBool::new(false),
            poison_logged: AtomicBool::new(false),
            reader_open: AtomicBool::new(false),
        }
    }

    /// Sin vigilancia de bloqueo del sistema el almacén no se puede abrir.
    pub(crate) fn set_monitor_ready(&self, ready: bool) {
        self.monitor_ready.store(ready, Ordering::SeqCst);
    }

    /// El núcleo tiene abierto el lector de códigos con el almacén desbloqueado.
    pub(crate) fn reader_is_open(&self) -> bool {
        self.reader_open.load(Ordering::SeqCst)
    }

    /// El almacén está cerrado y ninguna operación lo tiene ocupado.
    pub(crate) fn is_idle_and_locked(&self) -> bool {
        self.controller
            .try_lock()
            .is_ok_and(|mut controller| controller.view().locked)
    }

    /// Revoca sin avisar ni registrar: retira la cámara y cierra el almacén.
    pub(crate) fn enforce_lock(&self) -> RevokeLock {
        self.reader_open.store(false, Ordering::SeqCst);
        self.revoked.store(true, Ordering::SeqCst);
        lock_on_revoke(&self.controller, Controller::lock)
    }

    pub(crate) fn revoke(&self, app: &tauri::AppHandle, reason: &'static str) {
        let outcome = self.enforce_lock();
        log_revoke(reason, outcome);
        notify(app, ui_event::PRIVACY_LOCK);
    }
}

/// El candado envenenado no se recupera y la interfaz sondea cada segundo: el
/// error se anota una vez por proceso, aunque cada llamada siga rechazándose.
fn log_controller_poisoned(logged: &AtomicBool) {
    if !logged.swap(true, Ordering::SeqCst) {
        tracing::error!(target: LOG_TARGET, event_name = "ipc.controller_poisoned",
            "Controlador inutilizable tras un fallo anterior"
        );
    }
}

/// Diálogos nativos de archivo. Si la sesión se revoca mientras están
/// abiertos, la elección se descarta.
struct NativeDialogs {
    shared: Arc<Shared>,
}

impl NativeDialogs {
    fn unless_revoked(&self, path: Option<PathBuf>) -> Option<PathBuf> {
        if self.shared.revoked.load(Ordering::SeqCst) {
            None
        } else {
            path
        }
    }
}

impl Dialogs for NativeDialogs {
    fn open(&self, kind: FileKind) -> Option<PathBuf> {
        let (name, extensions): (&str, &[&str]) = match kind {
            FileKind::Transcript => ("Conversación exportada", &["txt", "json"]),
            FileKind::Exchange => ("Archivo SealedLines", &["slines"]),
        };
        let dialog = rfd::FileDialog::new().add_filter(name, extensions);
        self.unless_revoked(dialog.pick_file())
    }
    fn save(&self, name: &str) -> Option<PathBuf> {
        let path = rfd::FileDialog::new()
            .set_file_name(name)
            .add_filter("SealedLines", &["slines"])
            .save_file();
        self.unless_revoked(path)
    }
}

#[tauri::command]
pub(crate) async fn dispatch(
    action: Action,
    state: tauri::State<'_, Arc<Shared>>,
    window: tauri::WebviewWindow,
) -> Result<View, Rejection> {
    if !authorized(window.label(), "dispatch") {
        return Err(Rejection::UnauthorizedWindow);
    }
    let shared = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || run_action(&shared, action))
        .await
        .map_err(|_| {
            tracing::error!(target: LOG_TARGET, event_name = "ipc.task_failed",
                "La operación terminó con un fallo no controlado"
            );
            Rejection::TaskFailed
        })?
}

/// Ejecuta una acción en el núcleo. Una revocación pendiente se aplica antes
/// y después: la vista que vuelve nunca muestra un almacén ya revocado.
fn run_action(shared: &Arc<Shared>, action: Action) -> Result<View, Rejection> {
    let mut controller = shared.controller.lock().map_err(|_| {
        log_controller_poisoned(&shared.poison_logged);
        Rejection::ControllerPoisoned
    })?;
    if shared.revoked.swap(false, Ordering::SeqCst) {
        controller.lock();
    }
    if matches!(action, Action::Unlock { .. }) && !shared.monitor_ready.load(Ordering::SeqCst) {
        tracing::warn!(target: LOG_TARGET, event_name = "session.monitor_unavailable",
            "Apertura rechazada: no hay vigilancia de bloqueo del sistema"
        );
        return Err(Rejection::MonitorUnavailable);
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
}

/// El lector de códigos está en pantalla y el almacén sigue abierto.
fn reader_open(view: &View) -> bool {
    !view.locked && matches!(view.screen, Screen::Scan { .. })
}

/// Solo la ventana principal puede hablar con el núcleo.
fn authorized(label: &str, command: &'static str) -> bool {
    let allowed = label == MAIN_WINDOW;
    if !allowed {
        tracing::warn!(target: LOG_TARGET, event_name = "ipc.unauthorized_window",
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
pub(crate) enum UiErrorKind {
    Render,
    UnhandledError,
    UnhandledRejection,
    IpcRejected,
}

fn log_ui_error(kind: UiErrorKind) {
    match kind {
        UiErrorKind::Render => tracing::error!(target: LOG_TARGET, event_name = "ui.error",
            kind = "render",
            "Fallo en la interfaz"
        ),
        UiErrorKind::UnhandledError => tracing::error!(target: LOG_TARGET, event_name = "ui.error",
            kind = "unhandled_error",
            "Fallo en la interfaz"
        ),
        UiErrorKind::UnhandledRejection => {
            tracing::error!(target: LOG_TARGET, event_name = "ui.error",
                kind = "unhandled_rejection",
                "Fallo en la interfaz"
            )
        }
        UiErrorKind::IpcRejected => tracing::warn!(target: LOG_TARGET, event_name = "ui.error",
            kind = "ipc_rejected",
            "La interfaz recibió un rechazo del núcleo"
        ),
    }
}

#[tauri::command]
pub(crate) fn report_ui_error(
    kind: UiErrorKind,
    window: tauri::WebviewWindow,
) -> Result<(), Rejection> {
    if !authorized(window.label(), "report_ui_error") {
        return Err(Rejection::UnauthorizedWindow);
    }
    log_ui_error(kind);
    Ok(())
}

#[cfg(test)]
mod tests;
