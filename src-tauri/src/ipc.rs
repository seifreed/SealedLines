//! Frontera con la vista web: los dos comandos que admite el núcleo, quién
//! puede llamarlos y cómo se revoca la sesión mientras hay una llamada en curso.
use sealedlines_desktop::{
    Action, Adapters, Controller, Dialogs, FileKind, Rejection, Screen, UiErrorKind, UiEvent, View,
    WatchFlag, payload::DialogLabel,
};
use sealedlines_qr::QrCodes;
use sealedlines_store::{DiskFiles, SystemClock, SystemEntropy, VaultGate};
use std::{
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex, MutexGuard, TryLockError,
        atomic::{AtomicBool, Ordering},
    },
};
use tauri::Emitter;

use crate::LOG_TARGET;

/// Única ventana que puede hablar con el núcleo y recibir la cámara.
pub(crate) const MAIN_WINDOW: &str = "main";

/// Motivos por los que se revoca la sesión. Son identificadores fijos: lo único
/// que llega al registro sobre la causa de un bloqueo.
pub(crate) mod reason {
    pub(crate) const WINDOW_CLOSED: &str = "window_closed";
    pub(crate) const SUSPEND: &str = "suspend";
    /// La sesión o la pantalla se bloquearon.
    pub(crate) const SESSION_LOCK: &str = "session_lock";
    /// La sesión dejó de ser la activa: otra persona puede usar el equipo.
    pub(crate) const SESSION_INACTIVE: &str = "session_inactive";
    pub(crate) const MONITOR_LOST: &str = "monitor_lost";
    /// La persona cierra la sesión o apaga el equipo (Windows).
    #[cfg(any(target_os = "macos", target_os = "windows", test))]
    pub(crate) const SESSION_END: &str = "session_end";
    /// Todas las pantallas se apagaron (Windows).
    #[cfg(any(target_os = "macos", target_os = "windows", test))]
    pub(crate) const DISPLAY_OFF: &str = "display_off";
    /// Aviso del monitor de energía que esta versión no conoce: se revoca,
    /// porque no se sabe qué dice de la persona.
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
/// bajo `root`, archivos en disco, reloj y azar del sistema, códigos QR y el
/// testigo `watch` de la vigilancia de sesión.
pub(crate) fn controller(root: PathBuf, watch: WatchFlag) -> Controller {
    Controller::new(Adapters {
        vaults: Box::new(VaultGate::new(root)),
        watch: Box::new(watch),
        files: Box::new(DiskFiles),
        clock: Box::new(SystemClock),
        entropy: Box::new(SystemEntropy),
        codes: Box::new(QrCodes),
    })
}

/// Estado que comparten los comandos, la vigilancia de sesión y la ventana.
pub(crate) struct Shared {
    controller: Mutex<Controller>,
    revoked: AtomicBool,
    /// Testigo que el núcleo consulta antes de abrir un almacén.
    watch: WatchFlag,
    /// El envenenamiento del controlador ya consta en el registro.
    poison_logged: AtomicBool,
    /// El núcleo tiene abierto el lector de códigos: única situación en la
    /// que la vista web puede recibir la cámara.
    reader_open: AtomicBool,
    /// Carpeta que propone el diálogo de guardar una salida.
    exports: Option<PathBuf>,
}

impl Shared {
    /// Estado inicial: almacén cerrado y sin vigilancia de sesión confirmada.
    /// `exports` es la carpeta de documentos del sistema, si la hay.
    pub(crate) fn new(root: PathBuf, exports: Option<PathBuf>) -> Self {
        let watch = WatchFlag::default();
        Self {
            controller: Mutex::new(controller(root, watch.clone())),
            revoked: AtomicBool::new(false),
            watch,
            poison_logged: AtomicBool::new(false),
            reader_open: AtomicBool::new(false),
            exports,
        }
    }

    /// Anota si hay vigilancia de bloqueo del sistema. Sin ella el núcleo
    /// no abre ningún almacén: la regla es suya, aquí solo se le informa.
    pub(crate) fn set_monitor_ready(&self, ready: bool) {
        self.watch.set(ready);
    }

    /// El núcleo tiene abierto el lector de códigos con el almacén desbloqueado.
    pub(crate) fn reader_is_open(&self) -> bool {
        self.reader_open.load(Ordering::SeqCst)
    }

    /// Pone al día la sesión sin que la interfaz lo pida: se aplica una
    /// revocación pendiente, el núcleo aplica el bloqueo por inactividad si
    /// toca y la cámara sigue a la pantalla que queda. Dice si el almacén
    /// está cerrado; con una operación en curso no toca nada y responde que
    /// no, porque ella dejará el estado. Un controlador envenenado cuenta
    /// como bloqueado: se cierra lo que tuviera abierto y se retira la cámara.
    pub(crate) fn settle_when_free(&self) -> bool {
        let mut controller = match self.controller.try_lock() {
            Ok(controller) => controller,
            Err(TryLockError::Poisoned(poisoned)) => {
                self.close_poisoned(&mut poisoned.into_inner());
                return true;
            }
            Err(TryLockError::WouldBlock) => return false,
        };
        // Una revocación que encontró el candado ocupado y a la que no ha
        // seguido ninguna acción se aplica aquí, a lo sumo un segundo tarde.
        if self.revoked.swap(false, Ordering::SeqCst) {
            controller.lock();
        }
        let view = controller.view();
        self.settle(&mut controller, view).locked
    }

    /// Deja que la cámara siga a la pantalla de `view` y devuelve la vista
    /// que vale. El permiso se publica antes de mirar si hay una revocación
    /// pendiente: una que llegue en cualquier momento, o bien encuentra el
    /// permiso ya publicado y lo retira ella, o bien deja la marca a tiempo
    /// de que se vea aquí, se cierre el almacén y se retire el permiso. En
    /// ningún orden queda la cámara concedida con la sesión revocada.
    fn settle(&self, controller: &mut Controller, view: View) -> View {
        self.reader_open.store(reader_open(&view), Ordering::SeqCst);
        if self.revoked.swap(false, Ordering::SeqCst) {
            controller.lock();
            self.reader_open.store(false, Ordering::SeqCst);
            return controller.view();
        }
        view
    }

    /// Cierra lo que quedara abierto en un controlador cuyo candado envenenó
    /// un fallo anterior: el almacén, y con él el lector y la cámara. El
    /// fallo se anota una vez por proceso.
    fn close_poisoned(&self, controller: &mut Controller) {
        log_controller_poisoned(&self.poison_logged);
        controller.lock();
        self.reader_open.store(false, Ordering::SeqCst);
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
        notify(app, UiEvent::PrivacyLock.name());
    }
}

/// El candado envenenado no se recupera y la interfaz sondea cada segundo: el
/// error se anota una vez por proceso, aunque cada llamada que no sea de
/// protección siga rechazándose.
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

/// Extensiones que el diálogo de elegir ofrece para cada clase de archivo.
/// El nombre del filtro no está aquí: lo envía la interfaz en su idioma.
fn extensions(kind: FileKind) -> &'static [&'static str] {
    match kind {
        FileKind::Transcript => &["txt", "json"],
        FileKind::Exchange => &["slines"],
    }
}

/// Diálogo para guardar una salida. Abre siempre en `exports`: sin fijarla,
/// el sistema propone la última carpeta usada, que suele ser la del archivo
/// importado, y una entrega acabaría junto a la conversación original sin
/// que nadie lo haya elegido.
fn save_dialog(name: &str, exports: Option<&Path>) -> rfd::FileDialog {
    let dialog = rfd::FileDialog::new()
        .set_file_name(name)
        .add_filter("SealedLines", &["slines"]);
    match exports {
        Some(directory) => dialog.set_directory(directory),
        None => dialog,
    }
}

impl Dialogs for NativeDialogs {
    fn open(&self, kind: FileKind, filter: &DialogLabel) -> Option<PathBuf> {
        let dialog = rfd::FileDialog::new().add_filter(filter.as_str(), extensions(kind));
        self.unless_revoked(dialog.pick_file())
    }
    fn save(&self, name: &str) -> Option<PathBuf> {
        let path = save_dialog(name, self.shared.exports.as_deref()).save_file();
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

/// El controlador para ejecutar `action`. Un candado envenenado por un
/// fallo anterior cierra antes que nada el almacén que quedara abierto, y
/// solo deja pasar las acciones que protegen: bloquear, volver al inicio y
/// el borrado de pánico no pueden depender de que lo anterior terminara
/// bien. El resto se rechaza, porque el estado de una acción que falló a
/// medias no se da por bueno.
fn controller_for<'a>(
    shared: &'a Shared,
    action: &Action,
) -> Result<MutexGuard<'a, Controller>, Rejection> {
    match shared.controller.lock() {
        Ok(controller) => Ok(controller),
        Err(poisoned) => {
            let mut controller = poisoned.into_inner();
            // También retira la cámara: una acción rechazada aquí no llega
            // a publicar el permiso que corresponde a su vista.
            shared.close_poisoned(&mut controller);
            if action.is_protective() {
                Ok(controller)
            } else {
                Err(Rejection::ControllerPoisoned)
            }
        }
    }
}

/// Ejecuta una acción en el núcleo. Una revocación pendiente se aplica antes
/// y después: la vista que vuelve nunca muestra un almacén ya revocado, y la
/// cámara sigue a la pantalla que decide el núcleo, no a la interfaz.
fn run_action(shared: &Arc<Shared>, action: Action) -> Result<View, Rejection> {
    let mut controller = controller_for(shared, &action)?;
    if shared.revoked.swap(false, Ordering::SeqCst) {
        controller.lock();
    }
    let view = controller.dispatch(
        action,
        &NativeDialogs {
            shared: shared.clone(),
        },
    );
    Ok(shared.settle(&mut controller, view))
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
