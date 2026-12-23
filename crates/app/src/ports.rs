//! Puertos de la aplicación: lo que los casos de uso piden al sistema. Cada
//! uno invierte una dependencia real (almacén cifrado, disco, reloj) y deja
//! probar los casos de uso sin ella. Son mínimos: las reglas viven en los
//! casos de uso, no en quien implementa el puerto. No hay puerto de
//! aleatoriedad ni de claves: las genera el dominio con sus bibliotecas.
use super::{
    error::VaultError,
    operation::{OperationId, Reservation, ReservedOutput},
    phrase::Phrase,
};
use sealedlines_protocol::{SourceCase, ViewerCase};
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

/// Almacén abierto de un modo: sus expedientes y las salidas que cada uno
/// tiene reservadas. El adaptador guarda y carga; no decide nada sobre lo
/// que guarda.
pub trait CaseStore {
    /// Modo al que pertenece el almacén.
    fn mode(&self) -> Mode;
    /// Una página de expedientes, en orden estable.
    fn list_cases(&self, page: usize) -> Result<Vec<CaseEntry>, VaultError>;
    /// Si hay un expediente con ese identificador de recibo.
    fn contains_case(&self, id: &str) -> Result<bool, VaultError>;
    /// Si algún expediente guardado lleva esa etiqueta de destinatario.
    fn label_in_use(&self, label: &str) -> Result<bool, VaultError>;
    /// Carga un expediente de la fuente repitiendo su verificación.
    fn load_source(&self, id: &str) -> Result<SourceCase, VaultError>;
    /// Carga un expediente del lector repitiendo su verificación.
    fn load_viewer(&self, id: &str) -> Result<ViewerCase, VaultError>;
    /// Guarda el estado completo de un expediente de la fuente y, en la
    /// misma transacción, reserva la salida si la hay.
    fn save_source(
        &mut self,
        case: &SourceCase,
        reservation: Option<Reservation<'_>>,
    ) -> Result<(), VaultError>;
    /// Guarda el estado completo de un expediente del lector y, en la misma
    /// transacción, reserva la salida si la hay.
    fn save_viewer(
        &mut self,
        case: &ViewerCase,
        reservation: Option<Reservation<'_>>,
    ) -> Result<(), VaultError>;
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

/// Almacén abierto tal como lo entrega la puerta: puede cambiar de hilo.
pub type OpenStore = Box<dyn CaseStore + Send>;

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

/// Puerta de los almacenes: uno por modo, cada uno con su registro de
/// guarda, que es lo que permite reconocer la frase de coacción sin
/// conservarla. Solo ofrece operaciones sueltas: cuándo se destruye, qué y
/// en qué orden lo decide el caso de uso ([`crate::session`]).
pub trait StoreGate {
    /// Hay un almacén creado para el modo.
    fn exists(&self, mode: Mode) -> bool;
    /// Deja lista la carpeta privada donde viven los almacenes.
    fn prepare(&self) -> Result<(), DirectoryUnavailable>;
    /// Crea el almacén del modo, cifrado con la frase, y lo entrega abierto.
    /// No sustituye uno existente ni toca el registro de guarda.
    fn create(&self, mode: Mode, phrase: Phrase) -> Result<OpenStore, VaultError>;
    /// Abre con su frase el almacén del modo.
    fn unlock(&self, mode: Mode, phrase: Phrase) -> Result<OpenStore, VaultError>;
    /// La frase abre el almacén del modo. No lo deja abierto ni deja
    /// constancia del intento.
    fn opens(&self, mode: Mode, phrase: &Phrase) -> bool;
    /// La frase es la de coacción guardada para el modo. Cuesta lo mismo que
    /// probar una frase en el almacén y no deja constancia.
    fn guard_matches(&self, mode: Mode, phrase: &Phrase) -> bool;
    /// Guarda la frase de coacción del modo en su registro de guarda; con
    /// `None`, lo deja sin ninguna frase que lo abra.
    fn set_guard(&self, mode: Mode, phrase: Option<&Phrase>) -> Result<(), GuardUnsaved>;
    /// Repone el registro de guarda si falta y renueva su fecha, para que
    /// no señale cuándo se configuró algo. Si falla, el almacén funciona
    /// igual.
    fn refresh_guard(&self, mode: Mode);
    /// Destruye el almacén del modo y todo lo que lo acompaña. Si otra
    /// sesión lo tiene abierto no toca nada.
    fn destroy(&self, mode: Mode) -> Result<(), VaultError>;
    /// Retira la carpeta de los almacenes si quedó vacía.
    fn forget_directory(&self);
    /// Ejecuta `steps` sin que ninguno deje constancia y deja en su lugar
    /// la de un desbloqueo corriente del modo: una apertura si terminan
    /// bien y una frase que no abre, con ese mismo error, si fallan.
    fn as_plain_unlock(&self, mode: Mode, steps: GateSteps<'_>) -> Result<OpenStore, VaultError>;
}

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

/// Paso en el que falló la escritura de un archivo de intercambio.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WriteStep {
    /// Localizar la carpeta de destino.
    Parent,
    /// Crear el archivo temporal junto al destino.
    Tempfile,
    /// Escribir los bytes.
    Write,
    /// Confirmar el archivo en disco.
    Sync,
    /// Dar al archivo su nombre definitivo, sin sustituir otro.
    Persist,
    /// Confirmar la carpeta en disco.
    DirSync,
}
impl WriteStep {
    /// Palabra fija del paso para el diagnóstico.
    pub fn name(self) -> &'static str {
        match self {
            Self::Parent => "parent",
            Self::Tempfile => "tempfile",
            Self::Write => "write",
            Self::Sync => "sync",
            Self::Persist => "persist",
            Self::DirSync => "dir_sync",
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
    /// Escribe un archivo nuevo y lo confirma en disco. Nunca sustituye uno
    /// existente: en ese caso falla en [`WriteStep::Persist`].
    fn write_new(&self, path: &Path, bytes: &[u8]) -> Result<(), WriteFailure>;
}

/// Reloj del equipo.
pub trait Clock {
    /// Instante monótono: caducidad de las vistas de consentimiento.
    fn now(&self) -> Instant;
    /// Hora de pared, como tiempo desde la época Unix: mide la inactividad
    /// aunque el equipo se suspenda y delata un reloj que retrocede.
    fn wall(&self) -> Duration;
}

/// Puertos de un caso de uso de intercambio.
pub struct Exchange<'a> {
    /// Almacén abierto del modo que exige el caso de uso.
    pub store: &'a mut dyn CaseStore,
    /// Archivos de intercambio.
    pub files: &'a dyn ExchangeFiles,
    /// Reloj para las caducidades.
    pub clock: &'a dyn Clock,
}
