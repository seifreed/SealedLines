//! Puertos de la aplicación: lo que los casos de uso piden al sistema. Cada
//! uno invierte una dependencia real (almacén cifrado, disco, reloj) y deja
//! probar los casos de uso sin ella. Son mínimos: las reglas viven en los
//! casos de uso, no en quien implementa el puerto. No hay puerto de
//! aleatoriedad ni de claves: las genera el dominio con sus bibliotecas.
use super::{
    error::{DuressError, VaultError},
    operation::{OperationId, Reservation, ReservedOutput},
};
use sealedlines_protocol::{SourceCase, ViewerCase};
use std::{
    path::Path,
    time::{Duration, Instant},
};
use zeroize::Zeroizing;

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

/// Expedientes de un almacén abierto. El adaptador los guarda y los carga
/// enteros; no decide nada sobre ellos.
pub trait Cases {
    /// Modo al que pertenece el almacén.
    fn mode(&self) -> Mode;
    /// Identificadores de una página de expedientes, en orden estable.
    fn list_cases(&self, page: usize) -> Result<Vec<String>, VaultError>;
    /// Si hay un expediente con ese identificador de recibo.
    fn contains_case(&self, id: &str) -> Result<bool, VaultError>;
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
}

/// Salidas reservadas de un almacén abierto: lo que se va a escribir fuera
/// consta antes dentro.
pub trait Outbox {
    /// Bytes exactos de una salida reservada.
    fn reserved(&self, id: &str, operation_id: &OperationId) -> Result<Vec<u8>, VaultError>;
    /// Anota que la salida reservada ya está escrita fuera del almacén.
    fn mark_written(&mut self, id: &str, operation_id: &OperationId) -> Result<(), VaultError>;
    /// Salidas reservadas de un expediente, en orden estable.
    fn outputs(&self, id: &str) -> Result<Vec<ReservedOutput>, VaultError>;
}

/// Almacén abierto de un modo: expedientes y salidas reservadas.
pub trait CaseStore: Cases + Outbox {}
impl<T: Cases + Outbox> CaseStore for T {}

/// Almacén abierto tal como lo entrega la puerta: puede cambiar de hilo.
pub type OpenStore = Box<dyn CaseStore + Send>;

/// La carpeta privada de los almacenes no se pudo preparar. El motivo ya
/// consta en el registro de quien lo intentó.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DirectoryUnavailable;

/// Puerta de los almacenes: existencia, creación, desbloqueo y destrucción.
pub trait StoreGate {
    /// Hay un almacén creado para el modo.
    fn exists(&self, mode: Mode) -> bool;
    /// Deja lista la carpeta privada donde viven los almacenes.
    fn prepare(&self) -> Result<(), DirectoryUnavailable>;
    /// Crea el almacén del modo, sin frase de coacción.
    fn create(
        &self,
        mode: Mode,
        phrase: Zeroizing<String>,
        confirmation: Zeroizing<String>,
    ) -> Result<OpenStore, VaultError>;
    /// Abre el almacén del modo. Con la frase de coacción destruye los
    /// almacenes y entrega uno vacío, sin que se distinga de una apertura.
    fn unlock(&self, mode: Mode, phrase: Zeroizing<String>) -> Result<OpenStore, VaultError>;
    /// Guarda `phrase` como frase de coacción del modo si `current` abre su
    /// almacén. Quien llama ya ha validado las dos frases.
    fn set_duress(
        &self,
        mode: Mode,
        current: &Zeroizing<String>,
        phrase: &Zeroizing<String>,
    ) -> Result<(), DuressError>;
    /// Retira la frase de coacción del modo.
    fn clear_duress(&self, mode: Mode) -> Result<(), DuressError>;
    /// Borrado de pánico: destruye los almacenes de `modes`. Sigue con los
    /// demás si uno falla y devuelve el fallo más grave.
    fn destroy(&self, modes: &[Mode]) -> Result<(), VaultError>;
    /// Retira la carpeta de los almacenes si quedó vacía.
    fn forget_directory(&self);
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
