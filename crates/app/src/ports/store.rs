//! Almacenes: el índice de expedientes, lo que guarda cada lado y el almacén
//! abierto de un modo.
use crate::{
    error::VaultError,
    operation::{OperationId, Reservation, ReservedOutput},
};
use sealedlines_protocol::{SourceCase, ViewerCase};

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
    ///
    /// Una salida ya reservada con ese identificador **no se sustituye**:
    /// conserva sus bytes y su anotación de escrita, y la llamada no falla.
    /// Quien repite una operación reserva otra vez sin consultar antes, y lo
    /// que ya salió del almacén sigue siendo lo que consta en él.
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
    ///
    /// Una salida ya reservada con ese identificador **no se sustituye**:
    /// conserva sus bytes y su anotación de escrita, y la llamada no falla.
    /// Quien repite una operación reserva otra vez sin consultar antes, y lo
    /// que ya salió del almacén sigue siendo lo que consta en él.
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
