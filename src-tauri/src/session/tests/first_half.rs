//! Auditoría 9, B1: una revocación que llega mientras la primera mitad de
//! una acción tiene tomado el controlador se aplica antes de soltarlo. El
//! diálogo no se abre sobre un almacén que ya estaba cerrado la última vez
//! que se miró, y la cámara sigue a la pantalla que deja la primera mitad
//! también cuando termina preguntando. Cada prueba intercala la revocación
//! en un punto distinto del camino hasta el diálogo (decisión 0045).
use super::*;
use crate::test_support::scratch;
use sealedlines_app::ports::Clock;
use sealedlines_desktop::{FileKind, Refusal, payload::DialogLabel};
use std::sync::{OnceLock, Weak};

/// Revocación preparada para llegar en mitad de una acción.
#[derive(Default)]
pub(super) struct Trap {
    pub(super) armed: AtomicBool,
    target: OnceLock<Weak<Shared>>,
    /// Cómo encontró el candado cada revocación que saltó.
    pub(super) found: Mutex<Vec<RevokeLock>>,
}
impl Trap {
    /// Revoca la sesión, una vez, si está armada.
    fn spring(&self) {
        if !self.armed.swap(false, Ordering::SeqCst) {
            return;
        }
        let shared = self.target.get().and_then(Weak::upgrade).unwrap();
        self.found.lock().unwrap().push(shared.enforce_lock());
    }
}

/// Reloj del sistema que hace saltar la trampa cuando el núcleo lo consulta:
/// dentro de una acción, con el controlador tomado, que es donde un aviso
/// del sistema encuentra el candado ocupado.
struct RevokingClock(Arc<Trap>);
impl Clock for RevokingClock {
    fn now(&self) -> Instant {
        self.0.spring();
        SystemClock.now()
    }
    fn wall(&self) -> Duration {
        self.0.spring();
        SystemClock.wall()
    }
}

/// Adaptador real con el almacén abierto, salvo por el reloj con trampa.
pub(super) fn trapped(root: PathBuf) -> (Arc<Shared>, Arc<Trap>) {
    let trap = Arc::new(Trap::default());
    let watch = WatchFlag::default();
    let controller = Controller::new(Adapters {
        vaults: Box::new(VaultGate::new(root)),
        watch: Box::new(watch.clone()),
        files: Box::new(DiskFiles),
        clock: Box::new(RevokingClock(trap.clone())),
        entropy: Box::new(SystemEntropy),
        codes: Box::new(QrCodes),
    });
    let shared = Arc::new(Shared::over(controller, watch, None));
    shared.set_monitor_ready(true);
    assert!(trap.target.set(Arc::downgrade(&shared)).is_ok());
    unlock(&shared);
    (shared, trap)
}

/// Diálogo de pega que cuenta las veces que se abre; la persona lo cierra
/// sin elegir nada.
#[derive(Default)]
pub(super) struct CountedDialog {
    pub(super) opened: AtomicUsize,
}
impl Dialogs for CountedDialog {
    fn open(&self, _: FileKind, _: &DialogLabel) -> Option<PathBuf> {
        self.opened.fetch_add(1, Ordering::SeqCst);
        None
    }
    fn save(&self, _: Option<&str>) -> Option<PathBuf> {
        self.opened.fetch_add(1, Ordering::SeqCst);
        None
    }
}

/// La acción que abre el diálogo de elegir una conversación.
pub(super) fn import() -> Action {
    action(r#"{"type":"import","filter":"Filtro ficticio"}"#)
}

/// La revocación llega mientras `begin` tiene el controlador: lo encuentra
/// tomado. La primera mitad no puede soltarlo sin verla: cierra el almacén y
/// no pregunta nada.
#[test]
fn revocation_during_the_first_half_never_opens_the_dialog() {
    let (_temp, root) = scratch();
    let (shared, trap) = trapped(root);
    let dialog = CountedDialog::default();
    trap.armed.store(true, Ordering::SeqCst);
    let view = run_with(&shared, import(), &dialog).unwrap();
    assert_eq!(*trap.found.lock().unwrap(), [RevokeLock::Busy]);
    assert_eq!(dialog.opened.load(Ordering::SeqCst), 0);
    assert!(view.locked);
    assert_eq!(view.error_code, Some("UI_LOCKED"));
    assert!(matches!(view.screen, Screen::Unlock { exists: true }));
    assert!(!store_is_open(&shared));
    assert!(!shared.reader_is_open());
}

/// Sin revocación la misma acción pregunta una vez y deja el almacén abierto:
/// la trampa sin armar no cambia nada.
#[test]
fn first_half_without_a_revocation_asks_once() {
    let (_temp, root) = scratch();
    let (shared, trap) = trapped(root);
    let dialog = CountedDialog::default();
    let view = run_with(&shared, import(), &dialog).unwrap();
    assert!(trap.found.lock().unwrap().is_empty());
    assert_eq!(dialog.opened.load(Ordering::SeqCst), 1);
    assert!(!view.locked);
    assert!(store_is_open(&shared));
}

/// La pregunta abierta que la primera mitad dejó se retira al cerrar: la
/// misma acción, repetida tras volver a abrir el almacén, pregunta de nuevo.
#[test]
fn action_refused_in_its_first_half_can_be_repeated_after_unlocking() {
    let (_temp, root) = scratch();
    let (shared, trap) = trapped(root);
    let dialog = CountedDialog::default();
    trap.armed.store(true, Ordering::SeqCst);
    assert!(run_with(&shared, import(), &dialog).unwrap().locked);
    unlock(&shared);
    let view = run_with(&shared, import(), &dialog).unwrap();
    assert!(!view.locked);
    assert_eq!(dialog.opened.load(Ordering::SeqCst), 1);
}

/// La acción que pregunta, intercalando una revocación la vez `nth` que
/// pasa por `point`. Devuelve la vista, cómo encontró el controlador la
/// revocación y cuántas veces se abrió el diálogo.
fn import_revoked_at(point: Point, nth: usize) -> (View, Vec<RevokeLock>, usize) {
    let (_temp, root) = scratch();
    let shared = unlocked(&root);
    let dialog = CountedDialog::default();
    let revoked = revoking_at(&shared, point, nth);
    let view = run_with(&shared, import(), &dialog).unwrap();
    assert!(!store_is_open(&shared));
    assert!(!shared.reader_is_open());
    (view, found(&revoked), dialog.opened.load(Ordering::SeqCst))
}

/// La primera mitad terminó y va a soltar el controlador para preguntar:
/// la revocación lo encuentra tomado. No puede soltarlo sin verla, así que
/// sale con el almacén cerrado y no se pregunta nada.
#[test]
fn revocation_racing_the_end_of_the_first_half_is_applied_before_releasing() {
    let (view, found, opened) = import_revoked_at(Point::Leaving, 1);
    assert_eq!(found, [RevokeLock::Busy]);
    assert_eq!(opened, 0);
    assert!(view.locked);
    assert_eq!(view.error_code, Some("UI_LOCKED"));
}

/// Lo mismo un instante antes, con la primera mitad recién terminada.
#[test]
fn revocation_after_begin_and_before_settling_opens_no_dialog() {
    let (view, found, opened) = import_revoked_at(Point::Begun, 1);
    assert_eq!(found, [RevokeLock::Busy]);
    assert_eq!(opened, 0);
    assert_eq!(view.error_code, Some("UI_LOCKED"));
}

/// La revocación llega con el controlador ya suelto y antes de mirar: lo
/// encuentra libre y cierra ella. La pregunta se guía por el núcleo, que ya
/// no espera ninguna respuesta, y el diálogo no se abre.
#[test]
fn revocation_between_the_first_half_and_the_look_opens_no_dialog() {
    let (view, found, opened) = import_revoked_at(Point::Released, 1);
    assert_eq!(found, [RevokeLock::Locked]);
    assert_eq!(opened, 0);
    assert!(view.locked);
    assert_eq!(view.error_code, Some("UI_LOCKED"));
}

/// La revocación llega justo mientras se mira, con el controlador tomado
/// para mirar: la mirada la aplica antes de soltarlo y el diálogo tampoco se
/// abre, aunque al mirar el núcleo aún esperaba la respuesta.
#[test]
fn revocation_arriving_during_the_look_before_asking_opens_no_dialog() {
    let (view, found, opened) = import_revoked_at(Point::Looking, 1);
    assert_eq!(found, [RevokeLock::Busy]);
    assert_eq!(opened, 0);
    assert!(view.locked);
    assert_eq!(view.error_code, Some("UI_LOCKED"));
}

/// Y la que llega cuando la mirada ya va a soltar el controlador.
#[test]
fn revocation_racing_the_end_of_the_look_opens_no_dialog() {
    let (view, found, opened) = import_revoked_at(Point::Leaving, 2);
    assert_eq!(found, [RevokeLock::Busy]);
    assert_eq!(opened, 0);
    assert_eq!(view.error_code, Some("UI_LOCKED"));
}

/// La primera mitad de la acción que pregunta, hecha a mano: la pregunta
/// que deja abierta y la cuenta de revocaciones con la que entró.
fn asked(shared: &Shared) -> (Asking, u64) {
    let entered = shared.revocations();
    let mut hold = shared.hold(entered, false).unwrap();
    let Step::Ask(asking) = hold.controller().begin(import()) else {
        panic!("la importación pregunta qué archivo")
    };
    hold.release_to_ask();
    (asking, entered)
}

/// Sin revocación ni cierre, la pregunta se hace.
#[test]
fn question_still_awaited_and_not_revoked_is_asked() {
    let (_temp, root) = scratch();
    let (shared, _trap) = trapped(root);
    let dialog = CountedDialog::default();
    let (asking, entered) = asked(&shared);
    assert!(shared.still_awaits(&asking, entered));
    assert_eq!(
        shared.ask(&asking, entered, &dialog),
        None,
        "la persona no elige nada"
    );
    assert_eq!(dialog.opened.load(Ordering::SeqCst), 1);
}

/// Auditoría 10, menor 1: si el vigilante cierra la sesión por inactividad
/// entre las dos mitades, o la cierra una acción que protege mientras la
/// primera espera a preguntar, el diálogo no se abre: bloquear retira la
/// pregunta.
#[test]
fn protective_action_before_asking_opens_no_dialog() {
    let (_temp, root) = scratch();
    let (shared, _trap) = trapped(root);
    let dialog = CountedDialog::default();
    let (asking, entered) = asked(&shared);
    assert!(
        run_action(&shared, action(r#"{"type":"lock"}"#))
            .unwrap()
            .locked
    );
    assert!(!shared.still_awaits(&asking, entered));
    assert_eq!(shared.ask(&asking, entered, &dialog), None);
    assert_eq!(dialog.opened.load(Ordering::SeqCst), 0);
}

/// La pregunta puede dejar de esperarse sin que el almacén se cierre: un
/// borrado de pánico sin confirmar se rechaza, pero es una orden de la
/// persona y retira la pregunta abierta. El diálogo no se abre aunque la
/// sesión siga abierta.
#[test]
fn question_withdrawn_with_the_store_still_open_is_not_asked() {
    let (_temp, root) = scratch();
    let (shared, _trap) = trapped(root);
    let dialog = CountedDialog::default();
    let (asking, entered) = asked(&shared);
    let unconfirmed = action(r#"{"type":"panic","scope":"all","confirmed":false}"#);
    assert_eq!(
        run_action(&shared, unconfirmed).unwrap().error,
        Some(Refusal::ConfirmWipe)
    );
    assert!(store_is_open(&shared));
    assert!(!shared.still_awaits(&asking, entered));
    assert_eq!(shared.ask(&asking, entered, &dialog), None);
    assert_eq!(dialog.opened.load(Ordering::SeqCst), 0);
}

/// Un controlador envenenado tampoco pregunta: se cierra lo abierto y la
/// segunda mitad se rechaza.
#[test]
fn poisoned_controller_before_asking_opens_no_dialog() {
    let (_temp, root) = scratch();
    let (shared, _trap) = trapped(root);
    let dialog = CountedDialog::default();
    let (asking, entered) = asked(&shared);
    poison(&shared);
    assert_eq!(shared.ask(&asking, entered, &dialog), None);
    assert_eq!(dialog.opened.load(Ordering::SeqCst), 0);
    assert!(!store_is_open(&shared));
}

/// Diálogo de pega que anota si la cámara seguía concedida al abrirse.
#[derive(Default)]
struct CameraProbe<'shared> {
    shared: Option<&'shared Shared>,
    granted: Mutex<Vec<bool>>,
}
impl Dialogs for CameraProbe<'_> {
    fn open(&self, _: FileKind, _: &DialogLabel) -> Option<PathBuf> {
        let granted = self.shared.is_some_and(Shared::reader_is_open);
        self.granted.lock().unwrap().push(granted);
        None
    }
    fn save(&self, _: Option<&str>) -> Option<PathBuf> {
        None
    }
}

/// Elegir un archivo desde el lector de códigos lo cierra en el núcleo. El
/// permiso de cámara se retira al terminar la primera mitad, no cuando la
/// persona contesta: con el diálogo abierto la vista web ya no la recibe.
#[test]
fn camera_follows_the_screen_before_the_dialog_opens() {
    let (_temp, root) = scratch();
    let shared = scanning(&root);
    let dialog = CameraProbe {
        shared: Some(&shared),
        granted: Mutex::default(),
    };
    let choose = action(r#"{"type":"choose_exchange","filter":"Archivo"}"#);
    let view = run_with(&shared, choose, &dialog).unwrap();
    assert_eq!(*dialog.granted.lock().unwrap(), [false]);
    assert!(!view.locked);
    assert!(!shared.reader_is_open());
}
