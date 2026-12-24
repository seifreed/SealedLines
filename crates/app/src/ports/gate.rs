//! Puerta de los almacenes: crearlos, abrirlos y destruirlos, su registro de
//! guarda, la constancia de un desbloqueo y la vigilancia de sesión.
use super::store::{Mode, OpenStore};
use crate::{error::VaultError, phrase::Phrase};

/// La carpeta privada de los almacenes no se pudo preparar. El motivo ya
/// consta en el registro de quien lo intentó.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DirectoryUnavailable;

/// El registro de guarda no se pudo escribir. No deja constancia: nada de lo
/// que toca a la frase de coacción sale en el diagnóstico.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GuardUnsaved;

/// Pasos que la puerta ejecuta de una vez, a petición de un caso de uso.
pub type GateSteps<'a> = Box<dyn FnOnce() -> Result<OpenStore, VaultError> + 'a>;

/// Puerta de los almacenes, uno por modo: crearlos, abrirlos y destruirlos.
/// Solo ofrece operaciones sueltas: cuándo se destruye, qué y en qué orden
/// lo decide el caso de uso ([`crate::session`]).
pub trait StoreGate {
    /// Hay un almacén creado para el modo. Si no se puede comprobar, cuenta
    /// como que lo hay: nunca se ofrece crear uno sobre lo que no se ve.
    fn exists(&self, mode: Mode) -> bool;
    /// Deja lista la carpeta privada donde viven los almacenes.
    fn prepare(&self) -> Result<(), DirectoryUnavailable>;
    /// Crea el almacén del modo, cifrado con la frase, y lo entrega abierto.
    /// No sustituye uno existente.
    fn create(&self, mode: Mode, phrase: Phrase) -> Result<OpenStore, VaultError>;
    /// Abre con su frase el almacén del modo.
    fn unlock(&self, mode: Mode, phrase: Phrase) -> Result<OpenStore, VaultError>;
    /// La frase abre el almacén del modo. No lo deja abierto ni deja
    /// constancia del intento.
    fn opens(&self, mode: Mode, phrase: &Phrase) -> bool;
    /// Destruye el almacén del modo y todo lo que lo acompaña. Si otra
    /// sesión lo tiene abierto no toca nada.
    fn destroy(&self, mode: Mode) -> Result<(), VaultError>;
    /// Retira la carpeta de los almacenes si quedó vacía.
    fn forget_directory(&self);
}

/// Registro de guarda de cada modo: lo que permite reconocer la frase de
/// coacción sin conservarla. Nada de lo que hace deja constancia.
pub trait DuressGuard {
    /// La frase es la de coacción guardada para el modo. Cuesta lo mismo que
    /// probar una frase en el almacén.
    fn guard_matches(&self, mode: Mode, phrase: &Phrase) -> bool;
    /// Guarda la frase de coacción del modo; con `None`, deja el registro
    /// sin ninguna frase que lo abra.
    fn set_guard(&self, mode: Mode, phrase: Option<&Phrase>) -> Result<(), GuardUnsaved>;
    /// Repone el registro de guarda si falta y renueva su fecha, para que
    /// no señale cuándo se configuró algo. Si falla, el almacén funciona
    /// igual.
    fn refresh_guard(&self, mode: Mode);
}

/// Constancia de un desbloqueo en el diagnóstico de los almacenes.
pub trait UnlockRecord {
    /// Ejecuta `steps` sin que ninguno deje constancia y deja en su lugar
    /// la de un desbloqueo corriente del modo: una apertura si terminan
    /// bien y una frase que no abre, con ese mismo error, si fallan.
    fn as_plain_unlock(&self, mode: Mode, steps: GateSteps<'_>) -> Result<OpenStore, VaultError>;
}

/// Vigilancia del sistema que revoca la sesión cuando la persona deja el
/// equipo: bloqueo de pantalla, suspensión, cierre de sesión.
pub trait SessionWatch {
    /// La vigilancia está en marcha.
    fn watching(&self) -> bool;
}

/// Todo lo que un adaptador de almacenes ofrece. Quien compone la aplicación
/// guarda uno; cada caso de uso pide solo el puerto que necesita.
pub trait Vaults: StoreGate + DuressGuard + UnlockRecord {}
impl<T: StoreGate + DuressGuard + UnlockRecord> Vaults for T {}
