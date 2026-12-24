//! Frontera con la vista web: los dos comandos que admite el núcleo, quién
//! puede llamarlos y cómo se revoca la sesión mientras hay una llamada en curso.
//!
//! El candado del controlador nunca se retiene mientras la persona contesta
//! a un diálogo nativo: la acción se parte en dos (`begin` y `resume`) y el
//! candado se suelta entre ambas. Así revocar la sesión con un diálogo
//! abierto cierra el almacén en el acto, y el candado solo puede encontrarse
//! ocupado lo que dura una acción sin nadie esperando (decisión 0037).
use sealedlines_desktop::{
    Action, Adapters, Controller, Dialogs, FileKind, Rejection, Screen, Step, UiErrorKind, UiEvent,
    View, WatchFlag, payload::DialogLabel,
};
use sealedlines_qr::QrCodes;
use sealedlines_store::{DiskFiles, SystemClock, SystemEntropy, VaultGate};
use std::{
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex, MutexGuard, PoisonError, TryLockError,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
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
    /// La persona cierra la sesión o apaga el equipo (macOS y Windows).
    pub(crate) const SESSION_END: &str = "session_end";
    /// Todas las pantallas se apagaron (macOS y Windows).
    #[cfg(any(target_os = "macos", target_os = "windows", test))]
    pub(crate) const DISPLAY_OFF: &str = "display_off";
    /// Aviso del monitor de energía que esta versión no conoce: se revoca,
    /// porque no se sabe qué dice de la persona (macOS y Windows).
    #[cfg(any(target_os = "macos", target_os = "windows", test))]
    pub(crate) const POWER_MONITOR: &str = "power_monitor";

    /// El sistema espera a la aplicación antes de seguir con lo que motiva
    /// la revocación: va a suspender o a cerrar la sesión. Solo entonces
    /// merece la pena aguardar a que termine una acción en curso.
    pub(crate) fn system_waits(reason: &str) -> bool {
        matches!(reason, SUSPEND | SESSION_END)
    }
}

/// Cuánto se aguarda a que una acción en curso suelte el controlador cuando
/// el sistema espera a la aplicación para suspender o cerrar la sesión.
/// Ninguna acción espera a una persona con el candado tomado: lo más largo
/// es derivar la clave al abrir un almacén. Queda por debajo de los cinco
/// segundos que logind concede por omisión a un retraso de suspensión.
const SLEEP_PATIENCE: Duration = Duration::from_secs(3);
/// Cada cuánto se mira si el controlador quedó libre durante esa espera.
const SLEEP_POLL: Duration = Duration::from_millis(20);

/// Qué ocurrió con el candado del controlador al revocar la sesión.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RevokeLock {
    /// El almacén quedó cerrado en el acto.
    Locked,
    /// Un fallo anterior envenenó el candado; el almacén se cerró igualmente.
    Recovered,
    /// Hay una acción a medias con el controlador tomado: cerrará el almacén
    /// al terminar, cuando vea la marca `revoked`. Ninguna espera a una
    /// persona en ese estado.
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
    match outcome {
        RevokeLock::Locked => {}
        RevokeLock::Recovered => {
            tracing::error!(target: LOG_TARGET, event_name = "session.revoke_after_poison",
                reason,
                "Almacén cerrado tras un fallo anterior del controlador"
            );
        }
        RevokeLock::Busy => {
            tracing::warn!(target: LOG_TARGET, event_name = "session.revoke_pending",
                reason,
                "Hay una acción en curso: el almacén se cerrará cuando termine"
            );
        }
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
    /// Turno de las acciones de la persona: van de una en una, también
    /// mientras una de ellas espera la respuesta a un diálogo con el
    /// controlador libre. No lo piden las acciones que protegen, ni revocar,
    /// ni el vigilante.
    turn: Mutex<()>,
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
            turn: Mutex::new(()),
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

    /// La vigilancia de bloqueo del sistema consta como activa.
    #[cfg(test)]
    pub(crate) fn monitor_is_ready(&self) -> bool {
        self.watch.is_set()
    }

    /// El núcleo tiene abierto el lector de códigos con el almacén desbloqueado.
    pub(crate) fn reader_is_open(&self) -> bool {
        self.reader_open.load(Ordering::SeqCst)
    }

    /// Pone al día la sesión sin que la interfaz lo pida: se aplica una
    /// revocación pendiente, el núcleo aplica el bloqueo por inactividad si
    /// toca y la cámara sigue a la pantalla que queda. Dice si el almacén
    /// está cerrado; con una acción a medias no toca nada y responde que
    /// no, porque ella dejará el estado. Un diálogo abierto no cuenta: el
    /// controlador está libre mientras la persona contesta, y la inactividad
    /// se aplica igual. Un controlador envenenado cuenta como bloqueado: se
    /// cierra lo que tuviera abierto y se retira la cámara.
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
    /// No espera: con una acción a medias deja la marca y responde `Busy`.
    pub(crate) fn enforce_lock(&self) -> RevokeLock {
        self.reader_open.store(false, Ordering::SeqCst);
        self.revoked.store(true, Ordering::SeqCst);
        lock_on_revoke(&self.controller, Controller::lock)
    }

    /// Como [`Shared::enforce_lock`], pero si una acción tiene tomado el
    /// controlador aguarda, `patience` como mucho, a que lo suelte y el
    /// almacén quede cerrado. Responde `Busy` solo si se agota el plazo.
    fn enforce_lock_within(&self, patience: Duration) -> RevokeLock {
        let outcome = self.enforce_lock();
        if outcome != RevokeLock::Busy {
            return outcome;
        }
        let deadline = Instant::now() + patience;
        while Instant::now() < deadline {
            std::thread::sleep(SLEEP_POLL.min(patience));
            if self.settle_when_free() {
                return RevokeLock::Locked;
            }
        }
        RevokeLock::Busy
    }

    /// Revoca y lo anota, sin avisar a la interfaz. Si el sistema espera a
    /// la aplicación para suspender o cerrar la sesión, aguarda a que una
    /// acción en curso termine: quien llama puede dar por cerrado el almacén
    /// salvo que el registro diga `session.revoke_pending`.
    pub(crate) fn revoke_unannounced(&self, reason: &'static str) -> RevokeLock {
        let outcome = if reason::system_waits(reason) {
            self.enforce_lock_within(SLEEP_PATIENCE)
        } else {
            self.enforce_lock()
        };
        log_revoke(reason, outcome);
        outcome
    }

    pub(crate) fn revoke(&self, app: &tauri::AppHandle, reason: &'static str) {
        self.revoke_unannounced(reason);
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

/// Diálogos nativos de archivo. Se abren con el controlador libre: si la
/// sesión se revoca mientras están abiertos, el almacén se cierra en el acto
/// y el núcleo descarta la elección al recibirla.
struct NativeDialogs<'a> {
    /// Carpeta que propone el diálogo de guardar una salida.
    exports: Option<&'a Path>,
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
///
/// `name` es el nombre que la interfaz redactó para la salida, con su
/// extensión; sin él no se propone ninguno, porque el núcleo no escribe
/// textos. El nombre del producto que lleva el filtro no es un texto.
fn save_dialog(name: Option<&str>, exports: Option<&Path>) -> rfd::FileDialog {
    let dialog = rfd::FileDialog::new().add_filter("SealedLines", extensions(FileKind::Exchange));
    let dialog = match name {
        Some(name) => dialog.set_file_name(name),
        None => dialog,
    };
    match exports {
        Some(directory) => dialog.set_directory(directory),
        None => dialog,
    }
}

impl Dialogs for NativeDialogs<'_> {
    fn open(&self, kind: FileKind, filter: &DialogLabel) -> Option<PathBuf> {
        rfd::FileDialog::new()
            .add_filter(filter.as_str(), extensions(kind))
            .pick_file()
    }
    fn save(&self, name: Option<&str>) -> Option<PathBuf> {
        save_dialog(name, self.exports).save_file()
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

/// El controlador para ejecutar una acción. Un candado envenenado por un
/// fallo anterior cierra antes que nada el almacén que quedara abierto, y
/// solo deja pasar las acciones que protegen (`protective`): bloquear,
/// volver al inicio y el borrado de pánico no pueden depender de que lo
/// anterior terminara bien. El resto se rechaza, porque el estado de una
/// acción que falló a medias no se da por bueno.
fn controller_for(
    shared: &Shared,
    protective: bool,
) -> Result<MutexGuard<'_, Controller>, Rejection> {
    match shared.controller.lock() {
        Ok(controller) => Ok(controller),
        Err(poisoned) => {
            let mut controller = poisoned.into_inner();
            // También retira la cámara: una acción rechazada aquí no llega
            // a publicar el permiso que corresponde a su vista.
            shared.close_poisoned(&mut controller);
            if protective {
                Ok(controller)
            } else {
                Err(Rejection::ControllerPoisoned)
            }
        }
    }
}

/// El controlador con la revocación pendiente ya aplicada.
fn settled_controller(
    shared: &Shared,
    protective: bool,
) -> Result<MutexGuard<'_, Controller>, Rejection> {
    let mut controller = controller_for(shared, protective)?;
    if shared.revoked.swap(false, Ordering::SeqCst) {
        controller.lock();
    }
    Ok(controller)
}

/// Ejecuta una acción en el núcleo con los diálogos nativos.
fn run_action(shared: &Shared, action: Action) -> Result<View, Rejection> {
    let dialogs = NativeDialogs {
        exports: shared.exports.as_deref(),
    };
    run_with(shared, action, &dialogs)
}

/// Ejecuta una acción en el núcleo, preguntando con `dialogs` si hace falta.
/// Una revocación pendiente se aplica antes y después de cada mitad: la
/// vista que vuelve nunca muestra un almacén ya revocado, y la cámara sigue a
/// la pantalla que decide el núcleo, no a la interfaz.
///
/// El candado del controlador se toma dos veces y se suelta mientras la
/// persona contesta: en ese rato revocar, bloquear y borrar encuentran el
/// controlador libre. Las demás acciones esperan su turno, como cuando el
/// candado duraba toda la acción, y el núcleo descarta la respuesta si la
/// sesión ya no es la que hizo la pregunta.
fn run_with(shared: &Shared, action: Action, dialogs: &dyn Dialogs) -> Result<View, Rejection> {
    let protective = action.is_protective();
    // El turno no protege ningún dato, solo el orden: envenenado sirve igual.
    let _turn = (!protective).then(|| shared.turn.lock().unwrap_or_else(PoisonError::into_inner));
    let asking = {
        let mut controller = settled_controller(shared, protective)?;
        match controller.begin(action) {
            Step::Done(view) => return Ok(shared.settle(&mut controller, *view)),
            Step::Ask(asking) => asking,
        }
    };
    let chosen = asking.put_to(dialogs);
    let mut controller = settled_controller(shared, false)?;
    let view = controller.resume(asking, chosen);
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
