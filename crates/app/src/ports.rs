//! Puertos de la aplicación: lo que los casos de uso piden al sistema. Cada
//! uno invierte una dependencia real (almacén cifrado, disco, reloj) y deja
//! probar los casos de uso sin ella. Son mínimos: las reglas viven en los
//! casos de uso, no en quien implementa el puerto. El azar es un puerto del
//! dominio ([`Entropy`]): las claves y los identificadores los construye él
//! con sus bibliotecas, a partir de los bytes que le llegan por ahí.
use super::{
    error::VaultError,
    operation::{OperationId, Reservation, ReservedOutput},
    phrase::Phrase,
};
use sealedlines_protocol::{
    Entropy, SourceCase, ViewerCase,
    codes::{CodeError, Matrix},
};
use std::{
    path::Path,
    time::{Duration, Instant},
};

/// Lado de la conversación al que pertenece un almacén.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// Quien emite: guarda la conversación completa y las claves de emisión.
    Source,
    /// Quien comprueba: guarda solo lo que la fuente le ha entregado.
    Viewer,
}
impl Mode {
    /// Los dos modos, en el orden en que se enumeran.
    pub const ALL: [Self; 2] = [Self::Source, Self::Viewer];

    /// Palabra fija del modo para el diagnóstico.
    pub fn name(self) -> &'static str {
        match self {
            Self::Source => "source",
            Self::Viewer => "viewer",
        }
    }
}

/// Un expediente en la lista del almacén.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CaseEntry {
    /// Identificador de su recibo.
    pub id: String,
    /// Etiqueta del destinatario. Solo la fuente la tiene: el lector no
    /// conoce ningún nombre.
    pub label: Option<String>,
}

/// Expedientes que entrega cada página de [`CaseIndex::list_cases`]. Es parte
/// del contrato del puerto: todo adaptador pagina igual.
pub const CASES_PER_PAGE: usize = 100;

/// Lo que cualquier almacén abierto ofrece, sea del modo que sea: el índice
/// de sus expedientes y las salidas que cada uno tiene reservadas. El
/// adaptador guarda y carga; no decide nada sobre lo que guarda.
pub trait CaseIndex {
    /// Una página de [`CASES_PER_PAGE`] expedientes como mucho, en orden
    /// estable. Una página más allá del último expediente está vacía.
    fn list_cases(&self, page: usize) -> Result<Vec<CaseEntry>, VaultError>;
    /// Si hay un expediente con ese identificador de recibo.
    fn contains_case(&self, id: &str) -> Result<bool, VaultError>;
    /// Borra un expediente y sus salidas. Borrar uno que no existe no falla.
    fn delete_case(&mut self, id: &str) -> Result<(), VaultError>;
    /// Bytes exactos de una salida reservada: lo que se va a escribir fuera
    /// consta antes dentro.
    fn reserved(&self, id: &str, operation_id: &OperationId) -> Result<Vec<u8>, VaultError>;
    /// Anota que la salida reservada ya está escrita fuera del almacén.
    fn mark_written(&mut self, id: &str, operation_id: &OperationId) -> Result<(), VaultError>;
    /// Salidas reservadas de un expediente, en orden estable.
    fn outputs(&self, id: &str) -> Result<Vec<ReservedOutput>, VaultError>;
}

/// Almacén de quien emite: guarda la conversación completa y las claves de
/// emisión de cada expediente.
pub trait SourceStore: CaseIndex {
    /// Si algún expediente guardado lleva esa etiqueta de destinatario.
    fn label_in_use(&self, label: &str) -> Result<bool, VaultError>;
    /// Carga un expediente repitiendo su verificación.
    fn load_source(&self, id: &str) -> Result<SourceCase, VaultError>;
    /// Guarda el estado completo de un expediente y, en la misma
    /// transacción, reserva la salida si la hay.
    fn save_source(
        &mut self,
        case: &SourceCase,
        reservation: Option<Reservation<'_>>,
    ) -> Result<(), VaultError>;
}

/// Almacén de quien comprueba: guarda solo lo que la fuente le ha entregado.
pub trait ViewerStore: CaseIndex {
    /// Carga un expediente repitiendo su verificación.
    fn load_viewer(&self, id: &str) -> Result<ViewerCase, VaultError>;
    /// Guarda el estado completo de un expediente y, en la misma
    /// transacción, reserva la salida si la hay.
    fn save_viewer(
        &mut self,
        case: &ViewerCase,
        reservation: Option<Reservation<'_>>,
    ) -> Result<(), VaultError>;
}

/// Almacén abierto tal como lo entrega la puerta: el de un modo o el del
/// otro, nunca los dos. Cada caso de uso pide el que necesita, así que una
/// operación de la fuente sobre el almacén del lector no compila.
pub enum OpenStore {
    /// El de quien emite.
    Source(Box<dyn SourceStore + Send>),
    /// El de quien comprueba.
    Viewer(Box<dyn ViewerStore + Send>),
}
impl OpenStore {
    /// Modo al que pertenece.
    pub fn mode(&self) -> Mode {
        match self {
            Self::Source(_) => Mode::Source,
            Self::Viewer(_) => Mode::Viewer,
        }
    }
    /// Lo que comparte con el almacén del otro modo.
    pub fn index(&self) -> &dyn CaseIndex {
        match self {
            Self::Source(store) => &**store,
            Self::Viewer(store) => &**store,
        }
    }
    /// Lo que comparte con el almacén del otro modo, para cambiarlo.
    pub fn index_mut(&mut self) -> &mut dyn CaseIndex {
        match self {
            Self::Source(store) => &mut **store,
            Self::Viewer(store) => &mut **store,
        }
    }
    /// El almacén, para un caso de uso que vale en los dos modos.
    pub fn any(&mut self) -> AnyStore<'_> {
        match self {
            Self::Source(store) => AnyStore::Source(&mut **store),
            Self::Viewer(store) => AnyStore::Viewer(&mut **store),
        }
    }
    /// El almacén de la fuente, si este lo es.
    pub fn source(&mut self) -> Option<&mut dyn SourceStore> {
        match self {
            Self::Source(store) => Some(&mut **store),
            Self::Viewer(_) => None,
        }
    }
    /// El almacén del lector, si este lo es.
    pub fn viewer(&mut self) -> Option<&mut dyn ViewerStore> {
        match self {
            Self::Viewer(store) => Some(&mut **store),
            Self::Source(_) => None,
        }
    }
}

/// Almacén abierto, prestado a un caso de uso que vale en los dos modos y
/// hace con cada uno lo que le corresponde.
pub enum AnyStore<'a> {
    /// El de quien emite.
    Source(&'a mut dyn SourceStore),
    /// El de quien comprueba.
    Viewer(&'a mut dyn ViewerStore),
}
impl AnyStore<'_> {
    /// Modo al que pertenece.
    pub fn mode(&self) -> Mode {
        match self {
            Self::Source(_) => Mode::Source,
            Self::Viewer(_) => Mode::Viewer,
        }
    }
    /// Lo que comparte con el almacén del otro modo.
    pub fn index(&self) -> &dyn CaseIndex {
        match self {
            Self::Source(store) => &**store,
            Self::Viewer(store) => &**store,
        }
    }
    /// Lo que comparte con el almacén del otro modo, para cambiarlo.
    pub fn index_mut(&mut self) -> &mut dyn CaseIndex {
        match self {
            Self::Source(store) => &mut **store,
            Self::Viewer(store) => &mut **store,
        }
    }
}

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

/// Paso en el que se rechazó la lectura de un archivo de entrada.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReadStep {
    /// Abrir el archivo.
    Open,
    /// Consultar sus metadatos.
    Metadata,
    /// No es un archivo regular.
    NotRegular,
    /// Leer su contenido.
    Read,
    /// Supera el límite pedido.
    Limit,
}
impl ReadStep {
    /// Palabra fija del paso para el diagnóstico.
    pub fn name(self) -> &'static str {
        match self {
            Self::Open => "open",
            Self::Metadata => "metadata",
            Self::NotRegular => "not_regular",
            Self::Read => "read",
            Self::Limit => "limit",
        }
    }
}
/// Lectura rechazada: el paso y, si lo hubo, el tipo de error de E/S. Nunca
/// lleva la ruta.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReadFailure {
    /// Paso en el que se rechazó.
    pub step: ReadStep,
    /// Tipo de error de E/S, si lo hubo.
    pub kind: Option<std::io::ErrorKind>,
}

/// Paso en el que falló la escritura de un archivo de intercambio. Son los
/// pasos de la promesa del puerto, no los de quien la cumple: cómo se
/// consigue cada uno es cosa del adaptador.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WriteStep {
    /// Preparar el destino para recibir el archivo.
    Prepare,
    /// Escribir los bytes.
    Write,
    /// Dar al archivo su nombre, sin sustituir otro.
    Publish,
    /// Confirmar que lo escrito ya no depende de la memoria.
    Confirm,
}
impl WriteStep {
    /// Palabra fija del paso para el diagnóstico.
    pub fn name(self) -> &'static str {
        match self {
            Self::Prepare => "prepare",
            Self::Write => "write",
            Self::Publish => "publish",
            Self::Confirm => "confirm",
        }
    }
}
/// Escritura fallida: el paso y el tipo de error de E/S. Nunca lleva la ruta.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WriteFailure {
    /// Paso en el que falló.
    pub step: WriteStep,
    /// Tipo de error de E/S.
    pub kind: std::io::ErrorKind,
}

/// Archivos que la persona elige para intercambiar con el otro equipo.
pub trait ExchangeFiles {
    /// Lee un archivo regular de `limit` bytes como mucho, sin seguir enlaces.
    fn read(&self, path: &Path, limit: usize) -> Result<Vec<u8>, ReadFailure>;
    /// Escribe un archivo nuevo y lo confirma. Nunca sustituye uno
    /// existente: en ese caso falla en [`WriteStep::Publish`] con
    /// [`std::io::ErrorKind::AlreadyExists`].
    fn write_new(&self, path: &Path, bytes: &[u8]) -> Result<(), WriteFailure>;
    /// Ese nombre ya está ocupado, por lo que sea: [`Self::write_new`] lo
    /// rechazaría. Sirve para decirlo antes de comprometer nada; quien
    /// decide sigue siendo la escritura, así que lo que no se puede
    /// comprobar no cuenta como ocupado.
    fn is_taken(&self, path: &Path) -> bool;
}

/// Quien dibuja códigos para la cámara del otro equipo.
pub trait CodeDrawer {
    /// El código que lleva `frame` como contenido en bruto.
    fn draw(&self, frame: &[u8]) -> Result<Matrix, CodeError>;
}

/// Quien busca códigos en una imagen de cámara.
pub trait CodeReader {
    /// Contenido en bruto de cada código de una imagen de luminancia (un
    /// byte por píxel, por filas) cuya forma ya se comprobó. Sin códigos, la
    /// lista está vacía. No conserva la imagen.
    fn read(&self, width: usize, height: usize, luma: &[u8]) -> Result<Vec<Vec<u8>>, CodeError>;
}

/// Todo lo que un adaptador de códigos ofrece: dibujarlos y leerlos.
pub trait Codes: CodeDrawer + CodeReader {}
impl<T: CodeDrawer + CodeReader> Codes for T {}

/// Reloj del equipo.
pub trait Clock {
    /// Instante monótono: caducidad de las vistas de consentimiento.
    fn now(&self) -> Instant;
    /// Hora de pared, como tiempo desde la época Unix: mide la inactividad
    /// aunque el equipo se suspenda y delata un reloj que retrocede.
    fn wall(&self) -> Duration;
}

/// Puertos de un caso de uso de intercambio sobre el almacén `S`: el de la
/// fuente, el del lector o, para lo que vale en los dos, el que esté abierto.
pub struct Exchange<'a, S: ?Sized> {
    /// Almacén abierto del modo que exige el caso de uso.
    pub store: &'a mut S,
    /// Archivos de intercambio.
    pub files: &'a dyn ExchangeFiles,
    /// Reloj para las caducidades.
    pub clock: &'a dyn Clock,
    /// Fuente de azar para lo que se emite.
    pub entropy: &'a mut dyn Entropy,
}
