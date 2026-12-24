//! Auditoría 9, B1: una revocación que llega mientras la primera mitad de
//! una acción tiene tomado el controlador se aplica antes de soltarlo. El
//! diálogo no llega a abrirse sobre un almacén revocado, y la cámara sigue a
//! la pantalla que deja la primera mitad también cuando termina preguntando.
use super::*;
use crate::test_support::scratch;
use sealedlines_app::ports::Clock;
use sealedlines_desktop::{FileKind, payload::DialogLabel};
use std::sync::{OnceLock, Weak, atomic::AtomicUsize};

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

/// La revocación llega mientras `begin` tiene el controlador: encuentra el
/// candado ocupado y deja la marca. La primera mitad la ve antes de soltarlo,
/// cierra el almacén y no pregunta nada.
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
    assert!(!shared.revoked.load(Ordering::SeqCst));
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

/// Una revocación que llega cuando la primera mitad ya miró la marca y aún
/// no ha soltado el candado lo encuentra ocupado. La marca se ve antes de
/// preguntar: el diálogo no se abre y la segunda mitad cierra el almacén.
#[test]
fn revocation_racing_the_end_of_the_first_half_is_seen_before_asking() {
    let (_temp, root) = scratch();
    let (shared, _trap) = trapped(root);
    let dialog = CountedDialog::default();
    let mut controller = shared.controller.lock().unwrap();
    let begun = controller.begin(import());
    let Step::Ask(asking) = shared.settle_step(&mut controller, begun) else {
        panic!("sin revocación, la primera mitad pregunta")
    };
    assert_eq!(shared.enforce_lock(), RevokeLock::Busy);
    drop(controller);
    assert_eq!(shared.ask(&asking, &dialog), None);
    assert_eq!(dialog.opened.load(Ordering::SeqCst), 0);
    let mut controller = shared.settled_controller(false).unwrap();
    let view = controller.resume(asking, None);
    assert!(view.locked);
    assert_eq!(view.error_code, Some("UI_LOCKED"));
    drop(controller);
    assert!(!store_is_open(&shared));
}

/// Auditoría 10, menor 1: la marca que dejó esa revocación puede recogerla
/// el vigilante antes de que la acción llegue a preguntar. La pregunta no
/// se guía por la marca, sino por el núcleo: mira, con el controlador
/// tomado, si sigue esperando la respuesta, y el diálogo no se abre.
#[test]
fn revocation_applied_by_the_watchdog_before_asking_opens_no_dialog() {
    let (_temp, root) = scratch();
    let (shared, _trap) = trapped(root);
    let dialog = CountedDialog::default();
    let mut controller = shared.controller.lock().unwrap();
    let begun = controller.begin(import());
    let Step::Ask(asking) = shared.settle_step(&mut controller, begun) else {
        panic!("sin revocación, la primera mitad pregunta")
    };
    assert_eq!(shared.enforce_lock(), RevokeLock::Busy);
    drop(controller);
    assert!(shared.settle_when_free(), "el vigilante aplica la marca");
    assert!(!shared.revoked.load(Ordering::SeqCst));
    assert_eq!(shared.ask(&asking, &dialog), None);
    assert_eq!(dialog.opened.load(Ordering::SeqCst), 0);
}

/// Y la revocación que llega justo mientras se mira, con el controlador
/// tomado para mirar, lo encuentra ocupado y deja la marca: se ve al
/// soltarlo, y el diálogo tampoco se abre. La segunda mitad la aplica.
#[test]
fn revocation_arriving_during_the_look_before_asking_opens_no_dialog() {
    let (_temp, root) = scratch();
    let (shared, _trap) = trapped(root);
    let dialog = CountedDialog::default();
    let asking = {
        let mut controller = shared.controller.lock().unwrap();
        let begun = controller.begin(import());
        let Step::Ask(asking) = shared.settle_step(&mut controller, begun) else {
            panic!("sin revocación, la primera mitad pregunta")
        };
        asking
    };
    let awaited = {
        let looking = shared.settled_controller(false).unwrap();
        assert_eq!(shared.enforce_lock(), RevokeLock::Busy);
        looking.awaits(&asking)
    };
    assert!(awaited, "al mirar, el núcleo aún esperaba la respuesta");
    assert_eq!(shared.ask_unless_revoked(awaited, &asking, &dialog), None);
    assert_eq!(dialog.opened.load(Ordering::SeqCst), 0);
    let mut controller = shared.settled_controller(false).unwrap();
    let view = controller.resume(asking, None);
    assert_eq!(view.error_code, Some("UI_LOCKED"));
    drop(controller);
    assert!(!store_is_open(&shared));
}

/// Sin revocación ni cierre, la pregunta se hace.
#[test]
fn question_still_awaited_and_not_revoked_is_asked() {
    let (_temp, root) = scratch();
    let (shared, _trap) = trapped(root);
    let dialog = CountedDialog::default();
    let mut controller = shared.controller.lock().unwrap();
    let begun = controller.begin(import());
    let Step::Ask(asking) = shared.settle_step(&mut controller, begun) else {
        panic!("sin revocación, la primera mitad pregunta")
    };
    drop(controller);
    assert!(shared.still_awaits(&asking));
    assert_eq!(
        shared.ask(&asking, &dialog),
        None,
        "la persona no elige nada"
    );
    assert_eq!(dialog.opened.load(Ordering::SeqCst), 1);
    assert_eq!(shared.ask_unless_revoked(false, &asking, &dialog), None);
    assert_eq!(dialog.opened.load(Ordering::SeqCst), 1);
}

/// Lo mismo si la cierra una acción que protege mientras la primera espera
/// a preguntar: bloquear retira la pregunta y el diálogo no se abre.
#[test]
fn protective_action_before_asking_opens_no_dialog() {
    let (_temp, root) = scratch();
    let (shared, _trap) = trapped(root);
    let dialog = CountedDialog::default();
    let mut controller = shared.controller.lock().unwrap();
    let begun = controller.begin(import());
    let Step::Ask(asking) = shared.settle_step(&mut controller, begun) else {
        panic!("sin revocación, la primera mitad pregunta")
    };
    drop(controller);
    assert!(
        run_action(&shared, action(r#"{"type":"lock"}"#))
            .unwrap()
            .locked
    );
    assert_eq!(shared.ask(&asking, &dialog), None);
    assert_eq!(dialog.opened.load(Ordering::SeqCst), 0);
}

/// Un controlador envenenado tampoco pregunta: se cierra lo abierto y la
/// segunda mitad se rechaza.
#[test]
fn poisoned_controller_before_asking_opens_no_dialog() {
    let (_temp, root) = scratch();
    let (shared, _trap) = trapped(root);
    let dialog = CountedDialog::default();
    let mut controller = shared.controller.lock().unwrap();
    let begun = controller.begin(import());
    let Step::Ask(asking) = shared.settle_step(&mut controller, begun) else {
        panic!("sin revocación, la primera mitad pregunta")
    };
    drop(controller);
    poison(&shared);
    assert_eq!(shared.ask(&asking, &dialog), None);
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
