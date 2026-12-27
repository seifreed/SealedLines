//! Dobles en memoria de los puertos. Solo existen con la característica
//! `testing`, que se activa desde dev-dependencies: no se compilan en
//! producción. Sirven
//! para probar sin disco lo que el almacén y los archivos reales no dejan
//! provocar, como un fallo entre escribir un archivo y anotarlo.
mod clock;
mod files;
mod gate;
mod store;

pub use clock::FakeClock;
pub use files::MemoryFiles;
pub use gate::{FakeWatch, GateCall, MemoryGate, Watching};
pub use store::MemoryStore;

use std::sync::{Mutex, MutexGuard, PoisonError};

/// El contenido de un candado de estos dobles, aunque una prueba que falló
/// lo dejara envenenado.
fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Entregas del ejemplo ficticio, tal como las miran las pruebas.
pub trait DemoFiles {
    /// Entregas que la fuente ficticia ha emitido, en orden.
    fn files(&self) -> Vec<&[u8]>;
    /// La fuente ficticia, para preguntarle lo que recuerda.
    fn source(&self) -> &sealedlines_protocol::SourceCase;
}

/// Piezas de los casos de uso que la producción solo usa por dentro, para
/// las pruebas que las ejercitan sobre adaptadores reales.
pub mod internals {
    use crate::{
        AppError, grant, import, initial,
        ports::{ExchangeFiles, ViewerStore},
    };
    use sealedlines_protocol::{
        Envelope, ImportResult, transcript::ImportSession, verify_initial_envelope,
    };
    use std::path::Path;

    /// Incorpora una entrega inicial al almacén del lector. Devuelve el recibo.
    pub fn accept_initial(store: &mut dyn ViewerStore, bytes: &[u8]) -> Result<String, AppError> {
        let envelope = Envelope::read(bytes)?;
        let receipt_id = verify_initial_envelope(&envelope)?.receipt_id().to_owned();
        initial::accept_initial(store, &envelope)?;
        Ok(receipt_id)
    }
    /// Incorpora una ampliación al expediente del lector y lo guarda.
    pub fn accept_grant(
        store: &mut dyn ViewerStore,
        id: &str,
        bytes: &[u8],
    ) -> Result<ImportResult, AppError> {
        let envelope = Envelope::read(bytes)?;
        grant::accept_grant(store, id, &envelope).map(|accepted| accepted.result)
    }
    /// Lee una conversación exportada, como hace el trabajo previo a emitir.
    pub fn read_transcript(
        files: &dyn ExchangeFiles,
        path: &Path,
    ) -> Result<ImportSession, AppError> {
        import::read_transcript(files, path)
    }
    /// Lee un archivo de entrada acotado.
    pub fn read_bounded(
        files: &dyn ExchangeFiles,
        path: &Path,
        limit: usize,
    ) -> Result<Vec<u8>, AppError> {
        import::read_bounded(files, path, limit)
    }
}
