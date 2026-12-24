//! Dobles en memoria de los puertos. Solo existen con la característica
//! `testing`, que se activa desde dev-dependencies: no se compilan en
//! producción. Sirven
//! para probar sin disco lo que el almacén y los archivos reales no dejan
//! provocar, como un fallo entre escribir un archivo y anotarlo.
use super::{
    Mode, OperationId, Reservation, ReservedOutput, VaultError,
    phrase::Phrase,
    ports::{
        CASES_PER_PAGE, CaseEntry, CaseIndex, Clock, DirectoryUnavailable, DuressGuard,
        ExchangeFiles, GateSteps, GuardUnsaved, OpenStore, ReadFailure, ReadStep, SessionWatch,
        SourceStore, StoreGate, UnlockRecord, ViewerStore, WriteFailure, WriteStep,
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

/// Lo que el almacén en memoria guarda de un expediente.
struct Shelf {
    /// Etiqueta del destinatario; solo la fuente la tiene.
    label: Option<String>,
    /// Instantánea completa.
    state: Vec<u8>,
}

/// Contenido de un almacén en memoria.
#[derive(Default)]
struct Shelves {
    /// Cada expediente, por recibo.
    cases: BTreeMap<String, Shelf>,
    /// Bytes de cada salida reservada y si consta como escrita.
    outbox: BTreeMap<(String, OperationId), (Vec<u8>, bool)>,
    /// La próxima anotación de «escrita» falla, como un disco lleno.
    refuse_mark: bool,
    /// Ninguna lectura responde, como un almacén dañado bajo la sesión.
    refuse_reads: bool,
}
impl Shelves {
    /// Guarda el expediente y, si la hay, la salida; una ya reservada no
    /// cambia. Como el almacén real, no admite dos expedientes con la misma
    /// etiqueta.
    fn save(
        &mut self,
        id: &str,
        shelf: Shelf,
        reservation: Option<Reservation<'_>>,
    ) -> Result<(), VaultError> {
        if shelf.label.is_some() && self.labelled(shelf.label.as_deref(), id) {
            return Err(VaultError::Write);
        }
        self.cases.insert(id.into(), shelf);
        if let Some(reservation) = reservation {
            self.outbox
                .entry((id.into(), reservation.operation_id.clone()))
                .or_insert((reservation.bytes.to_vec(), false));
        }
        Ok(())
    }
    /// Lo guardado, si el almacén se deja leer.
    fn readable(&self) -> Result<&Self, VaultError> {
        if self.refuse_reads {
            return Err(VaultError::Open);
        }
        Ok(self)
    }
    /// Algún expediente distinto de `except` lleva esa etiqueta.
    fn labelled(&self, label: Option<&str>, except: &str) -> bool {
        self.cases
            .iter()
            .any(|(id, shelf)| id != except && shelf.label.as_deref() == label)
    }
}

/// Almacén en memoria. Sus copias comparten el contenido: la prueba conserva
/// una para mirar lo guardado mientras el caso de uso trabaja con otra. El
/// modo decide cómo lo entrega [`MemoryStore::open`]; el doble sabe guardar
/// los expedientes de los dos, y es el tipo con que cada caso de uso lo pide
/// el que impide mezclarlos.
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
    /// Hace fallar, o no, todas las lecturas: listar, abrir un expediente y
    /// consultar sus salidas.
    pub fn refuse_reads(&self, refuse: bool) {
        locked(&self.shelves).refuse_reads = refuse;
    }
    /// El almacén tal como lo entrega la puerta, según su modo.
    pub fn open(&self) -> OpenStore {
        match self.mode {
            Mode::Source => OpenStore::Source(Box::new(self.clone())),
            Mode::Viewer => OpenStore::Viewer(Box::new(self.clone())),
        }
    }
    fn state(&self, id: &str) -> Result<Vec<u8>, VaultError> {
        locked(&self.shelves)
            .readable()?
            .cases
            .get(id)
            .map(|shelf| shelf.state.clone())
            .ok_or(VaultError::Open)
    }
}
impl CaseIndex for MemoryStore {
    fn list_cases(&self, page: usize) -> Result<Vec<CaseEntry>, VaultError> {
        Ok(locked(&self.shelves)
            .readable()?
            .cases
            .iter()
            .skip(page.saturating_mul(CASES_PER_PAGE))
            .take(CASES_PER_PAGE)
            .map(|(id, shelf)| CaseEntry {
                id: id.clone(),
                label: shelf.label.clone(),
            })
            .collect())
    }
    fn contains_case(&self, id: &str) -> Result<bool, VaultError> {
        Ok(locked(&self.shelves).readable()?.cases.contains_key(id))
    }
    fn delete_case(&mut self, id: &str) -> Result<(), VaultError> {
        let mut shelves = locked(&self.shelves);
        shelves.cases.remove(id);
        shelves.outbox.retain(|(receipt, _), _| receipt != id);
        Ok(())
    }
    fn reserved(&self, id: &str, operation_id: &OperationId) -> Result<Vec<u8>, VaultError> {
        locked(&self.shelves)
            .readable()?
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
            .readable()?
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

impl SourceStore for MemoryStore {
    fn label_in_use(&self, label: &str) -> Result<bool, VaultError> {
        Ok(locked(&self.shelves).labelled(Some(label), ""))
    }
    fn load_source(&self, id: &str) -> Result<SourceCase, VaultError> {
        SourceCase::restore(&self.state(id)?).map_err(|_| VaultError::Open)
    }
    fn save_source(
        &mut self,
        case: &SourceCase,
        reservation: Option<Reservation<'_>>,
    ) -> Result<(), VaultError> {
        let shelf = Shelf {
            label: Some(case.recipient_label().to_owned()),
            state: case.snapshot().map_err(|_| VaultError::Write)?.to_vec(),
        };
        locked(&self.shelves).save(case.receipt_id(), shelf, reservation)
    }
}
impl ViewerStore for MemoryStore {
    fn load_viewer(&self, id: &str) -> Result<ViewerCase, VaultError> {
        ViewerCase::restore(&self.state(id)?).map_err(|_| VaultError::Open)
    }
    fn save_viewer(
        &mut self,
        case: &ViewerCase,
        reservation: Option<Reservation<'_>>,
    ) -> Result<(), VaultError> {
        let shelf = Shelf {
            label: None,
            state: case.snapshot().map_err(|_| VaultError::Write)?.to_vec(),
        };
        locked(&self.shelves).save(case.receipt_id(), shelf, reservation)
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
                step: WriteStep::Publish,
                kind: std::io::ErrorKind::AlreadyExists,
            });
        }
        disk.files.insert(path.into(), bytes.into());
        Ok(())
    }
    fn is_taken(&self, path: &Path) -> bool {
        locked(&self.disk).files.contains_key(path)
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

/// Un almacén creado: su frase, su contenido y su registro de guarda.
struct Created {
    phrase: Phrase,
    store: MemoryStore,
}

/// Lo que la puerta en memoria tiene de cada modo.
#[derive(Default)]
struct Rooms {
    /// Almacén de cada modo, si se creó.
    stores: Vec<(Mode, Created)>,
    /// Frase de coacción de cada modo, si se guardó.
    guards: Vec<(Mode, Zeroizing<String>)>,
    /// Modos cuyo almacén tiene abierto otra sesión: no se dejan destruir.
    held: Vec<Mode>,
    /// Modos cuyo borrado no se completa, con lo que dice el almacén.
    stuck: Vec<(Mode, VaultError)>,
    /// Operaciones que el caso de uso pidió, en orden.
    journal: Vec<GateCall>,
    /// El registro de guarda no se deja escribir, como un disco lleno.
    refuse_guard: bool,
}

/// Operación que un caso de uso pidió a la puerta en memoria.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GateCall {
    /// Crear el almacén de un modo.
    Create(Mode),
    /// Abrir el almacén de un modo.
    Unlock(Mode),
    /// Destruir el almacén de un modo.
    Destroy(Mode),
    /// Dejar el registro de guarda sin frase que lo abra.
    ClearGuard(Mode),
    /// Reponer el registro de guarda.
    RefreshGuard(Mode),
    /// Ejecutar unos pasos con la constancia de un desbloqueo corriente.
    PlainUnlock(Mode),
}

/// Puerta de almacenes en memoria, uno por modo, con sus registros de guarda.
/// Sus copias comparten el contenido.
#[derive(Clone, Default)]
pub struct MemoryGate {
    rooms: Arc<Mutex<Rooms>>,
}
impl MemoryGate {
    /// Copia del almacén de un modo, para mirar lo guardado.
    pub fn store(&self, mode: Mode) -> Option<MemoryStore> {
        locked(&self.rooms)
            .stores
            .iter()
            .find(|(owner, _)| *owner == mode)
            .map(|(_, created)| created.store.clone())
    }
    /// Otra sesión abre, o suelta, el almacén de un modo: mientras lo tiene
    /// no se puede destruir.
    pub fn hold(&self, mode: Mode, held: bool) {
        let mut rooms = locked(&self.rooms);
        rooms.held.retain(|owner| *owner != mode);
        if held {
            rooms.held.push(mode);
        }
    }
    /// El borrado del almacén de un modo no se completa y acaba con `error`,
    /// como un disco que no deja sobrescribir o eliminar.
    pub fn fail_destroy(&self, mode: Mode, error: VaultError) {
        locked(&self.rooms).stuck.push((mode, error));
    }
    /// Hace fallar, o no, la escritura del registro de guarda.
    pub fn refuse_guard(&self, refuse: bool) {
        locked(&self.rooms).refuse_guard = refuse;
    }
    /// Operaciones pedidas hasta ahora, en orden; la lista queda vacía.
    pub fn take_journal(&self) -> Vec<GateCall> {
        std::mem::take(&mut locked(&self.rooms).journal)
    }
    fn note(&self, call: GateCall) {
        locked(&self.rooms).journal.push(call);
    }
}
impl StoreGate for MemoryGate {
    fn exists(&self, mode: Mode) -> bool {
        self.store(mode).is_some()
    }
    fn prepare(&self) -> Result<(), DirectoryUnavailable> {
        Ok(())
    }
    fn create(&self, mode: Mode, phrase: Phrase) -> Result<OpenStore, VaultError> {
        self.note(GateCall::Create(mode));
        if self.exists(mode) {
            return Err(VaultError::Exists);
        }
        let store = MemoryStore::new(mode);
        locked(&self.rooms).stores.push((
            mode,
            Created {
                phrase,
                store: store.clone(),
            },
        ));
        Ok(store.open())
    }
    fn unlock(&self, mode: Mode, phrase: Phrase) -> Result<OpenStore, VaultError> {
        self.note(GateCall::Unlock(mode));
        locked(&self.rooms)
            .stores
            .iter()
            .find(|(owner, created)| *owner == mode && created.phrase.as_str() == phrase.as_str())
            .map(|(_, created)| created.store.open())
            .ok_or(VaultError::Open)
    }
    fn opens(&self, mode: Mode, phrase: &Phrase) -> bool {
        locked(&self.rooms)
            .stores
            .iter()
            .any(|(owner, created)| *owner == mode && created.phrase.as_str() == phrase.as_str())
    }
    fn destroy(&self, mode: Mode) -> Result<(), VaultError> {
        let mut rooms = locked(&self.rooms);
        rooms.journal.push(GateCall::Destroy(mode));
        if rooms.held.contains(&mode) {
            return Err(VaultError::Locked);
        }
        if let Some((_, error)) = rooms.stuck.iter().find(|(owner, _)| *owner == mode) {
            return Err(*error);
        }
        rooms.stores.retain(|(owner, _)| *owner != mode);
        rooms.guards.retain(|(owner, _)| *owner != mode);
        Ok(())
    }
    fn forget_directory(&self) {}
}
impl DuressGuard for MemoryGate {
    fn guard_matches(&self, mode: Mode, phrase: &Phrase) -> bool {
        locked(&self.rooms)
            .guards
            .iter()
            .any(|(owner, guard)| *owner == mode && guard.as_str() == phrase.as_str())
    }
    fn set_guard(&self, mode: Mode, phrase: Option<&Phrase>) -> Result<(), GuardUnsaved> {
        let mut rooms = locked(&self.rooms);
        if rooms.refuse_guard {
            return Err(GuardUnsaved);
        }
        rooms.guards.retain(|(owner, _)| *owner != mode);
        match phrase {
            Some(phrase) => rooms
                .guards
                .push((mode, Zeroizing::new(phrase.as_str().to_owned()))),
            None => rooms.journal.push(GateCall::ClearGuard(mode)),
        }
        Ok(())
    }
    fn refresh_guard(&self, mode: Mode) {
        self.note(GateCall::RefreshGuard(mode));
    }
}
impl UnlockRecord for MemoryGate {
    fn as_plain_unlock(&self, mode: Mode, steps: GateSteps<'_>) -> Result<OpenStore, VaultError> {
        self.note(GateCall::PlainUnlock(mode));
        // Falle lo que falle, quien llama ve una frase que no abre.
        steps().map_err(|_| VaultError::Open)
    }
}

/// Vigilancia de sesión siempre en marcha.
#[derive(Clone, Copy, Debug, Default)]
pub struct Watching;
impl SessionWatch for Watching {
    fn watching(&self) -> bool {
        true
    }
}

/// Vigilancia de sesión que la prueba enciende o apaga. Sus copias comparten
/// el estado.
#[derive(Clone)]
pub struct FakeWatch(Arc<Mutex<bool>>);
impl Default for FakeWatch {
    fn default() -> Self {
        Self(Arc::new(Mutex::new(true)))
    }
}
impl FakeWatch {
    /// La vigilancia arranca, o se pierde.
    pub fn set(&self, watching: bool) {
        *locked(&self.0) = watching;
    }
}
impl SessionWatch for FakeWatch {
    fn watching(&self) -> bool {
        *locked(&self.0)
    }
}

/// Entregas del ejemplo ficticio, tal como las miran las pruebas.
pub trait DemoFiles {
    /// Entregas que la fuente ficticia ha emitido, en orden.
    fn files(&self) -> Vec<&[u8]>;
}

/// Piezas de los casos de uso que la producción solo usa por dentro, para
/// las pruebas que las ejercitan sobre adaptadores reales.
pub mod internals {
    use crate::{
        AppError, grant, import, initial,
        ports::{ExchangeFiles, ViewerStore},
    };
    use sealedlines_protocol::{ImportResult, transcript::ImportSession, verify_initial};
    use std::path::Path;

    /// Incorpora una entrega inicial al almacén del lector. Devuelve el recibo.
    pub fn accept_initial(store: &mut dyn ViewerStore, bytes: &[u8]) -> Result<String, AppError> {
        let receipt_id = verify_initial(bytes)?.receipt_id().to_owned();
        initial::accept_initial(store, bytes)?;
        Ok(receipt_id)
    }
    /// Incorpora una ampliación al expediente del lector y lo guarda.
    pub fn accept_grant(
        store: &mut dyn ViewerStore,
        id: &str,
        bytes: &[u8],
    ) -> Result<ImportResult, AppError> {
        grant::accept_grant(store, id, bytes)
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
