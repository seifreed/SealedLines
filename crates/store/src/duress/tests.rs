//! Coacción y borrado sobre almacenes reales en disco. Aquí queda lo que comparten; cada tema
//! tiene su archivo.
use super::*;
use crate::{
    VaultGate,
    test_support::TEST_LOCK,
    tests::shared::private_temp,
    vault::{SourceVault, VaultError, ViewerVault},
};
use sealedlines_app::ports::{CaseIndex as _, OpenStore, SourceStore as _};
use sealedlines_app::test_support::Watching;
use sealedlines_app::{AppError, Confirmation, DuressError};
use sealedlines_protocol::Decision;
use sealedlines_protocol::{
    FrozenLine,
    test_support::{SystemTimed as _, issue_v1},
};

/// Aprobar una vista que no deja todo el tramo a la vista.
const APPROVE: Decision = Decision::Approve { confirm_all: false };
/// Aprobar confirmando que todo el tramo quedará visible.
const APPROVE_ALL: Decision = Decision::Approve { confirm_all: true };
const REAL: &str = "frase real sintética de las pruebas";
const DURESS: &str = "frase de coacción sintética de pruebas";
const WRONG: &str = "otra frase sintética que no abre nada";

/// La puerta real de la carpeta de `store` y el modo de ese almacén.
fn gate_of(store: &Path) -> (VaultGate, Mode) {
    let gate = VaultGate::new(store.parent().unwrap().to_path_buf());
    let mode = Mode::ALL
        .into_iter()
        .find(|mode| store.file_name().unwrap() == store_name(*mode))
        .unwrap();
    (gate, mode)
}
/// El caso de uso de la frase de coacción sobre la puerta real del almacén
/// `store`.
fn configure(
    store: &Path,
    current: &Zeroizing<String>,
    phrase: &Zeroizing<String>,
    confirmation: &Zeroizing<String>,
) -> Result<(), DuressError> {
    let (gate, mode) = gate_of(store);
    sealedlines_app::session::configure_duress(
        &gate,
        &gate,
        mode,
        current.clone(),
        phrase.clone(),
        confirmation,
    )
}
/// El caso de uso que retira la frase de coacción, sobre la puerta real.
fn clear(store: &Path) -> Result<(), DuressError> {
    let (gate, mode) = gate_of(store);
    sealedlines_app::session::clear_duress(&gate, mode)
}
/// El caso de uso que abre un almacén, con su vigilancia de sesión y su
/// regla de coacción, sobre la puerta real de la carpeta `root`. Sin frase
/// repetida: abre el que existe y no crea ninguno.
fn open(root: &Path, mode: Mode, phrase: Phrase) -> Result<OpenStore, AppError> {
    let gate = VaultGate::new(root.to_path_buf());
    let access = sealedlines_app::session::Access::over(&gate, &Watching);
    sealedlines_app::session::open_or_create(&access, mode, secret(phrase.as_str()), None)
}
/// [`open`] sobre un almacén que ya existe: cualquier rechazo que no venga
/// de él es un defecto de la prueba.
fn unlock(root: &Path, mode: Mode, phrase: Phrase) -> Result<OpenStore, VaultError> {
    match open(root, mode, phrase) {
        Ok(store) => Ok(store),
        Err(AppError::Vault(error)) => Err(error),
        Err(other) => panic!("rechazo ajeno al almacén: {other:?}"),
    }
}
/// Cierra el almacén que entregó el caso de uso y suelta su bloqueo.
trait Close {
    fn lock(self);
}
impl Close for OpenStore {
    fn lock(self) {
        drop(self);
    }
}
/// El almacén de la fuente que entregó el caso de uso de desbloqueo.
fn source(store: &mut OpenStore) -> &mut dyn sealedlines_app::ports::SourceStore {
    store.source().unwrap()
}
/// Recibos de la primera página del almacén.
fn ids(store: &dyn sealedlines_app::ports::CaseIndex) -> Vec<String> {
    let listed = store.list_cases(0).unwrap();
    listed.into_iter().map(|entry| entry.id).collect()
}
/// Una frase que cumple la política, como las que entrega el caso de uso.
fn phrase(text: &str) -> Phrase {
    Phrase::new(secret(text)).unwrap()
}
fn secret(text: &str) -> Zeroizing<String> {
    Zeroizing::new(text.into())
}
fn names(root: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(root)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}
/// Almacén de fuente con un expediente guardado y su registro de guarda.
fn populated(root: &Path) -> (PathBuf, String) {
    let store = root.join(store_name(Mode::Source));
    let mut vault = SourceVault::create(&store, phrase(REAL)).unwrap();
    ensure_guard(&store);
    let mut case = issue_v1(
        (1..=3)
            .map(|n| FrozenLine {
                alias: "A".into(),
                text: format!("MARCADOR_PRIVADO_BORRADO {n}"),
            })
            .collect(),
        "Destino ficticio".into(),
    )
    .unwrap();
    case.decide_now(case.preview_initial_now(&[3]).unwrap(), APPROVE)
        .unwrap();
    vault.save_source(&case, None).unwrap();
    let id = case.receipt_id().to_owned();
    vault.lock();
    (store, id)
}
/// Almacén vacío del lector, con su registro de guarda, junto al de la fuente.
fn empty_viewer(root: &Path) -> PathBuf {
    let viewer = root.join(store_name(Mode::Viewer));
    ViewerVault::create(&viewer, phrase(REAL)).unwrap().lock();
    ensure_guard(&viewer);
    viewer
}
/// Fija `DURESS` como frase de coacción del almacén `store`.
fn set_duress(store: &Path) {
    configure(store, &secret(REAL), &secret(DURESS), &secret(DURESS)).unwrap();
}
/// Las pruebas que provocan el fallo de borrado quitando permisos no
/// comprueban nada como superusuario, que escribe igual: ahí fallan en vez
/// de pasar en vacío. Quien las lance lo hace con un usuario sin
/// privilegios, también dentro de un contenedor.
#[cfg(unix)]
fn require_unprivileged() {
    // SAFETY: `geteuid` no recibe argumentos, no falla y no toca memoria.
    let user = unsafe { libc::geteuid() };
    assert_ne!(
        user, 0,
        "como superusuario los permisos no impiden la escritura: ejecuta las pruebas sin privilegios"
    );
}
#[cfg(unix)]
fn chmod(path: &Path, mode: u32) {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap();
}
/// Borra `store` con su carpeta en solo lectura: se puede sobrescribir, pero
/// no eliminar. Devuelve lo que dijo el borrado, con la carpeta ya accesible.
#[cfg(unix)]
fn destroy_in_read_only_folder(store: &Path) -> Result<(), VaultError> {
    let root = store.parent().unwrap();
    chmod(root, 0o500);
    let result = destroy_store(store);
    chmod(root, 0o700);
    result
}

mod guard;
mod log;
mod timing;
mod unlock;
mod wipe;
// Solo en Unix: el fallo se provoca quitando permisos a la carpeta o al
// archivo. En Windows no hay un equivalente que valga también para quien
// ejecuta las pruebas como administrador, así que allí `Wipe` y
// `WipeResidue` por un fallo de E/S no se ejercen: lo que sí se prueba en
// los tres sistemas es `WipeResidue` por contenido ajeno y `Wipe` por una
// segunda mirada a la carpeta que falla (`wipe_lock` y `wipe::tests`).
#[cfg(unix)]
mod wipe_failures;
mod wipe_lock;
