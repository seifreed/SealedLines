//! Pruebas de la sesión del adaptador, por tema, sobre los adaptadores
//! reales que compone `setup`. Aquí vive solo el apoyo que comparten entre
//! sí y con las del vigilante.
use super::{
    hold::reader_open,
    probe::Point,
    revoke::{RevokeLock, lock_on_revoke, log_revoke},
    *,
};
use crate::setup::compose;
use sealedlines_desktop::{Adapters, FileKind, Screen, payload::DialogLabel};
use sealedlines_qr::QrCodes;
use sealedlines_store::{DiskFiles, SystemClock, SystemEntropy, VaultGate};
use std::sync::{Arc, atomic::AtomicUsize};

mod abandoned;
mod asking;
mod crossings;
mod first_half;
mod log;
mod open_store;
mod races;
mod reader;
mod revoke;
mod unfinished_wipe;

/// Frase sintética del almacén de estas pruebas.
const PHRASE: &str = "frase sintética de pruebas ipc";

/// Estado compartido recién arrancado: bloqueado, con la vigilancia lista y sin lector.
fn shared_over(root: PathBuf) -> Shared {
    let shared = compose(root, None);
    shared.set_monitor_ready(true);
    shared
}

/// Una acción tal como llega de la interfaz.
fn action(json: &str) -> Action {
    serde_json::from_str(json).unwrap()
}

/// Nadie contesta: para las acciones que no preguntan nada.
struct NoDialogs;
impl Dialogs for NoDialogs {
    fn open(&self, _: FileKind, _: &DialogLabel) -> Option<PathBuf> {
        None
    }
    fn save(&self, _: Option<&str>) -> Option<PathBuf> {
        None
    }
}

/// Ejecuta una acción que no pregunta nada a la persona.
fn run_action(shared: &Shared, action: Action) -> Result<View, Rejection> {
    shared.run(action, &NoDialogs)
}

/// Ejecuta una acción preguntando con `dialogs`.
fn run_with(shared: &Shared, action: Action, dialogs: &dyn Dialogs) -> Result<View, Rejection> {
    shared.run(action, dialogs)
}

/// Crea, o abre si ya existe, el almacén de la fuente con las acciones de la interfaz.
fn unlock(shared: &Shared) {
    run_action(shared, action(r#"{"type":"select_mode","mode":"source"}"#)).unwrap();
    let unlock = format!(r#"{{"type":"unlock","phrase":"{PHRASE}","confirmation":"{PHRASE}"}}"#);
    assert!(!run_action(shared, action(&unlock)).unwrap().locked);
}

/// Estado compartido con el almacén de la fuente recién creado y abierto.
pub(crate) fn unlocked(root: &Path) -> Arc<Shared> {
    let shared = Arc::new(shared_over(root.to_owned()));
    unlock(&shared);
    shared
}

/// El almacén sigue abierto dentro del controlador, envenenado o no.
pub(crate) fn store_is_open(shared: &Shared) -> bool {
    let mut controller = shared
        .controller
        .unguarded()
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    !controller.view().locked
}

/// Almacén abierto con el lector de códigos en pantalla y la cámara concedida.
fn scanning(root: &Path) -> Arc<Shared> {
    let shared = unlocked(root);
    let view = run_action(&shared, action(r#"{"type":"scan_start"}"#)).unwrap();
    assert!(reader_open(&view));
    assert!(shared.reader_is_open());
    shared
}

/// Cómo encontró el controlador cada revocación que una prueba intercaló.
type Found = Arc<Mutex<Vec<RevokeLock>>>;

/// Deja preparada una revocación que llega, una sola vez, la vez número
/// `nth` que el protocolo pasa por `point`. Devuelve dónde queda anotado
/// cómo encontró el controlador.
fn revoking_at(shared: &Shared, point: Point, nth: usize) -> Found {
    let found = Found::default();
    let (passed, noted) = (AtomicUsize::new(0), found.clone());
    shared.probe.set(move |shared, reached| {
        if reached == point && passed.fetch_add(1, Ordering::SeqCst) + 1 == nth {
            let outcome = shared.enforce_lock();
            noted.lock().unwrap().push(outcome);
        }
    });
    found
}

/// Las revocaciones que una prueba intercaló, tal como encontraron el
/// controlador.
fn found(found: &Found) -> Vec<RevokeLock> {
    found.lock().unwrap().clone()
}

/// Deja envenenado el candado que `mutex` saca de `owner`, como un fallo con
/// él tomado.
fn poison_mutex<O, T>(owner: &Arc<O>, mutex: fn(&O) -> &Mutex<T>)
where
    O: Send + Sync + 'static,
    T: 'static,
{
    let poisoner = owner.clone();
    let _ = std::thread::spawn(move || {
        let _guard = mutex(&poisoner).lock().unwrap();
        // Sin mensaje: el fallo solo sirve para envenenar el candado.
        std::panic::resume_unwind(Box::new(()));
    })
    .join();
    assert!(mutex(owner).is_poisoned());
}

/// Deja envenenado el candado del controlador, como un fallo a media acción.
fn poison(shared: &Arc<Shared>) {
    poison_mutex(shared, |shared| shared.controller.unguarded());
}
