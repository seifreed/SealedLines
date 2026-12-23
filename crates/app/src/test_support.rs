//! Dobles en memoria de los puertos. Solo existen con la característica
//! `testing`, que se activa desde dev-dependencies: no se compilan en
//! producción. Sirven
//! para probar sin disco lo que el almacén y los archivos reales no dejan
//! provocar, como un fallo entre escribir un archivo y anotarlo.
use super::{
    DuressError, Mode, OperationId, Reservation, ReservedOutput, VaultError,
    ports::{
        Cases, Clock, DirectoryUnavailable, ExchangeFiles, OpenStore, Outbox, ReadFailure,
        ReadStep, StoreGate, WriteFailure, WriteStep,
    },
};
use sealedlines_protocol::{SourceCase, ViewerCase};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::{Duration, Instant},
};
use zeroize::Zeroizing;

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Expedientes por página, como el almacén real.
const CASES_PER_PAGE: usize = 100;

/// Contenido de un almacén en memoria.
#[derive(Default)]
struct Shelves {
    /// Instantánea de cada expediente, por recibo.
    cases: BTreeMap<String, Vec<u8>>,
    /// Bytes de cada salida reservada y si consta como escrita.
    outbox: BTreeMap<(String, OperationId), (Vec<u8>, bool)>,
    /// La próxima anotación de «escrita» falla, como un disco lleno.
    refuse_mark: bool,
}
impl Shelves {
    /// Guarda el estado y, si la hay, la salida; una ya reservada no cambia.
    fn save(&mut self, id: &str, state: Vec<u8>, reservation: Option<Reservation<'_>>) {
        self.cases.insert(id.into(), state);
        if let Some(reservation) = reservation {
            self.outbox
                .entry((id.into(), reservation.operation_id.clone()))
                .or_insert((reservation.bytes.to_vec(), false));
        }
    }
}

/// Almacén en memoria. Sus copias comparten el contenido: la prueba conserva
/// una para mirar lo guardado mientras el caso de uso trabaja con otra.
#[derive(Clone)]
pub struct MemoryStore {
    mode: Mode,
    shelves: Arc<Mutex<Shelves>>,
}
impl MemoryStore {
    /// Almacén vacío del modo dado.
    pub fn new(mode: Mode) -> Self {
        Self {
            mode,
            shelves: Arc::default(),
        }
    }
    /// Hace fallar, o no, la anotación de una salida como escrita.
    pub fn refuse_mark(&self, refuse: bool) {
        locked(&self.shelves).refuse_mark = refuse;
    }
    fn require(&self, mode: Mode) -> Result<(), VaultError> {
        if self.mode == mode {
            Ok(())
        } else {
            Err(VaultError::Mode)
        }
    }
    fn state(&self, id: &str) -> Result<Vec<u8>, VaultError> {
        locked(&self.shelves)
            .cases
            .get(id)
            .cloned()
            .ok_or(VaultError::Open)
    }
}
impl Cases for MemoryStore {
    fn mode(&self) -> Mode {
        self.mode
    }
    fn list_cases(&self, page: usize) -> Result<Vec<String>, VaultError> {
        Ok(locked(&self.shelves)
            .cases
            .keys()
            .skip(page.saturating_mul(CASES_PER_PAGE))
            .take(CASES_PER_PAGE)
            .cloned()
            .collect())
    }
    fn contains_case(&self, id: &str) -> Result<bool, VaultError> {
        Ok(locked(&self.shelves).cases.contains_key(id))
    }
    fn load_source(&self, id: &str) -> Result<SourceCase, VaultError> {
        self.require(Mode::Source)?;
        SourceCase::restore(&self.state(id)?).map_err(|_| VaultError::Open)
    }
    fn load_viewer(&self, id: &str) -> Result<ViewerCase, VaultError> {
        self.require(Mode::Viewer)?;
        ViewerCase::restore(&self.state(id)?).map_err(|_| VaultError::Open)
    }
    fn save_source(
        &mut self,
        case: &SourceCase,
        reservation: Option<Reservation<'_>>,
    ) -> Result<(), VaultError> {
        self.require(Mode::Source)?;
        let state = case.snapshot().map_err(|_| VaultError::Write)?.to_vec();
        locked(&self.shelves).save(case.receipt_id(), state, reservation);
        Ok(())
    }
    fn save_viewer(
        &mut self,
        case: &ViewerCase,
        reservation: Option<Reservation<'_>>,
    ) -> Result<(), VaultError> {
        self.require(Mode::Viewer)?;
        let state = case.snapshot().map_err(|_| VaultError::Write)?.to_vec();
        locked(&self.shelves).save(case.receipt_id(), state, reservation);
        Ok(())
    }
    fn delete_case(&mut self, id: &str) -> Result<(), VaultError> {
        let mut shelves = locked(&self.shelves);
        shelves.cases.remove(id);
        shelves.outbox.retain(|(receipt, _), _| receipt != id);
        Ok(())
    }
}
impl Outbox for MemoryStore {
    fn reserved(&self, id: &str, operation_id: &OperationId) -> Result<Vec<u8>, VaultError> {
        locked(&self.shelves)
            .outbox
            .get(&(id.into(), operation_id.clone()))
            .map(|(bytes, _)| bytes.clone())
            .ok_or(VaultError::Open)
    }
    fn mark_written(&mut self, id: &str, operation_id: &OperationId) -> Result<(), VaultError> {
        let mut shelves = locked(&self.shelves);
        if shelves.refuse_mark {
            return Err(VaultError::Write);
        }
        let entry = shelves
            .outbox
            .get_mut(&(id.into(), operation_id.clone()))
            .ok_or(VaultError::Write)?;
        entry.1 = true;
        Ok(())
    }
    fn outputs(&self, id: &str) -> Result<Vec<ReservedOutput>, VaultError> {
        Ok(locked(&self.shelves)
            .outbox
            .iter()
            .filter(|((receipt, _), _)| receipt == id)
            .map(|((_, operation_id), (_, written))| ReservedOutput {
                operation_id: operation_id.clone(),
                written: *written,
            })
            .collect())
    }
}

/// Estado de los archivos en memoria.
#[derive(Default)]
struct Disk {
    files: BTreeMap<PathBuf, Vec<u8>>,
    /// Fallo que devolverá la próxima escritura.
    next_write: Option<WriteFailure>,
}

/// Archivos de intercambio en memoria. Sus copias comparten el contenido.
#[derive(Clone, Default)]
pub struct MemoryFiles {
    disk: Arc<Mutex<Disk>>,
}
impl MemoryFiles {
    /// La próxima escritura falla en `step`, sin dejar ningún archivo.
    pub fn fail_next_write(&self, step: WriteStep, kind: std::io::ErrorKind) {
        locked(&self.disk).next_write = Some(WriteFailure { step, kind });
    }
    /// Bytes escritos en una ruta, si existe.
    pub fn contents(&self, path: &Path) -> Option<Vec<u8>> {
        locked(&self.disk).files.get(path).cloned()
    }
}
impl ExchangeFiles for MemoryFiles {
    fn read(&self, path: &Path, limit: usize) -> Result<Vec<u8>, ReadFailure> {
        let bytes = self.contents(path).ok_or(ReadFailure {
            step: ReadStep::Open,
            kind: Some(std::io::ErrorKind::NotFound),
        })?;
        if bytes.len() > limit {
            return Err(ReadFailure {
                step: ReadStep::Limit,
                kind: None,
            });
        }
        Ok(bytes)
    }
    fn write_new(&self, path: &Path, bytes: &[u8]) -> Result<(), WriteFailure> {
        let mut disk = locked(&self.disk);
        if let Some(failure) = disk.next_write.take() {
            return Err(failure);
        }
        if disk.files.contains_key(path) {
            return Err(WriteFailure {
                step: WriteStep::Persist,
                kind: std::io::ErrorKind::AlreadyExists,
            });
        }
        disk.files.insert(path.into(), bytes.into());
        Ok(())
    }
}

/// Reloj que solo avanza cuando la prueba lo dice. Sus copias comparten la hora.
#[derive(Clone)]
pub struct FakeClock {
    origin: Instant,
    /// Tiempo transcurrido en el reloj monótono y hora de pared.
    hands: Arc<Mutex<(Duration, Duration)>>,
}
impl Default for FakeClock {
    fn default() -> Self {
        Self::new()
    }
}
impl FakeClock {
    /// Hora de pared inicial: un instante cualquiera lejos de la época.
    const START: Duration = Duration::from_secs(1_800_000_000);

    /// Reloj detenido en una hora fija.
    pub fn new() -> Self {
        Self {
            origin: Instant::now(),
            hands: Arc::new(Mutex::new((Duration::ZERO, Self::START))),
        }
    }
    /// Pasa el tiempo en los dos relojes.
    pub fn advance(&self, time: Duration) {
        let mut hands = locked(&self.hands);
        hands.0 += time;
        hands.1 += time;
    }
    /// Alguien atrasa el reloj de pared; el monótono no retrocede.
    pub fn turn_back(&self, time: Duration) {
        let mut hands = locked(&self.hands);
        hands.1 = hands.1.saturating_sub(time);
    }
}
impl Clock for FakeClock {
    fn now(&self) -> Instant {
        self.origin + locked(&self.hands).0
    }
    fn wall(&self) -> Duration {
        locked(&self.hands).1
    }
}

/// Un almacén creado: su frase y su contenido.
struct Created {
    phrase: Zeroizing<String>,
    store: MemoryStore,
}

/// Puerta de almacenes en memoria, uno por modo. Sin coacción.
#[derive(Clone, Default)]
pub struct MemoryGate {
    stores: Arc<Mutex<Vec<(Mode, Created)>>>,
}
impl MemoryGate {
    /// Copia del almacén de un modo, para mirar lo guardado.
    pub fn store(&self, mode: Mode) -> Option<MemoryStore> {
        locked(&self.stores)
            .iter()
            .find(|(owner, _)| *owner == mode)
            .map(|(_, created)| created.store.clone())
    }
}
impl StoreGate for MemoryGate {
    fn exists(&self, mode: Mode) -> bool {
        self.store(mode).is_some()
    }
    fn prepare(&self) -> Result<(), DirectoryUnavailable> {
        Ok(())
    }
    fn create(
        &self,
        mode: Mode,
        phrase: Zeroizing<String>,
        confirmation: Zeroizing<String>,
    ) -> Result<OpenStore, VaultError> {
        if phrase.as_str() != confirmation.as_str() {
            return Err(VaultError::Phrase);
        }
        if self.exists(mode) {
            return Err(VaultError::Exists);
        }
        let store = MemoryStore::new(mode);
        locked(&self.stores).push((
            mode,
            Created {
                phrase,
                store: store.clone(),
            },
        ));
        Ok(Box::new(store))
    }
    fn unlock(&self, mode: Mode, phrase: Zeroizing<String>) -> Result<OpenStore, VaultError> {
        locked(&self.stores)
            .iter()
            .find(|(owner, created)| *owner == mode && created.phrase.as_str() == phrase.as_str())
            .map(|(_, created)| -> OpenStore { Box::new(created.store.clone()) })
            .ok_or(VaultError::Open)
    }
    fn set_duress(
        &self,
        _mode: Mode,
        _current: &Zeroizing<String>,
        _phrase: &Zeroizing<String>,
    ) -> Result<(), DuressError> {
        Err(DuressError::Write)
    }
    fn clear_duress(&self, _mode: Mode) -> Result<(), DuressError> {
        Ok(())
    }
    fn destroy(&self, modes: &[Mode]) -> Result<(), VaultError> {
        locked(&self.stores).retain(|(owner, _)| !modes.contains(owner));
        Ok(())
    }
    fn forget_directory(&self) {}
}

/// Piezas de los casos de uso que la producción solo usa por dentro, para
/// las pruebas que las ejercitan sobre adaptadores reales.
pub mod internals {
    use crate::{
        AppError, grant, import, initial,
        ports::{CaseStore, ExchangeFiles},
    };
    use sealedlines_protocol::ImportResult;
    use std::path::Path;

    /// Incorpora una entrega inicial al almacén del lector. Devuelve el recibo.
    pub fn accept_initial(store: &mut dyn CaseStore, bytes: &[u8]) -> Result<String, AppError> {
        initial::accept_initial(store, bytes)
    }
    /// Incorpora una ampliación al expediente del lector y lo guarda.
    pub fn accept_grant(
        store: &mut dyn CaseStore,
        id: &str,
        bytes: &[u8],
    ) -> Result<ImportResult, AppError> {
        grant::accept_grant(store, id, bytes)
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
