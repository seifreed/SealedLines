//! Puerta de almacenes en memoria y vigilancia de sesión de pega.
use super::{locked, store::MemoryStore};
use crate::{
    Mode, VaultError,
    phrase::Phrase,
    ports::{
        DirectoryUnavailable, DuressGuard, GateSteps, GuardUnsaved, OpenStore, SessionWatch,
        StoreGate, UnlockRecord,
    },
};
use std::sync::{Arc, Mutex};
use zeroize::Zeroizing;

/// Un almacén creado: su frase y su contenido.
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
    /// La carpeta de los almacenes no se deja preparar.
    refuse_prepare: bool,
}

/// Operación que un caso de uso pidió a la puerta en memoria.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GateCall {
    /// Preguntar si hay un almacén del modo.
    Exists(Mode),
    /// Preparar la carpeta de los almacenes.
    Prepare,
    /// Probar una frase contra el almacén de un modo, sin abrirlo.
    Opens(Mode),
    /// Comparar una frase con la de coacción del modo.
    GuardMatches(Mode),
    /// Guardar una frase de coacción para el modo.
    SetGuard(Mode),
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
    /// Retirar la carpeta de los almacenes.
    ForgetDirectory,
}

/// Puerta de almacenes en memoria, uno por modo, con sus registros de guarda.
/// Sus copias comparten el contenido. Anota en su diario cada operación de
/// sus puertos, también las que solo preguntan y las que fallan: «no pidió
/// nada a la puerta» es un diario vacío, sin excepciones. Lo que la prueba
/// mira por su cuenta va por [`Self::store`] y [`Self::guards`], que no son
/// del puerto y no se anotan.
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
    /// La frase es la de coacción guardada para el modo, mirada por la
    /// prueba: no es una operación del caso de uso y no consta en el diario.
    pub fn guards(&self, mode: Mode, phrase: &str) -> bool {
        locked(&self.rooms)
            .guards
            .iter()
            .any(|(owner, guard)| *owner == mode && guard.as_str() == phrase)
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
    /// Hace fallar, o no, la preparación de la carpeta de los almacenes.
    pub fn refuse_prepare(&self, refuse: bool) {
        locked(&self.rooms).refuse_prepare = refuse;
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
        self.note(GateCall::Exists(mode));
        self.store(mode).is_some()
    }
    fn prepare(&self) -> Result<(), DirectoryUnavailable> {
        self.note(GateCall::Prepare);
        if locked(&self.rooms).refuse_prepare {
            return Err(DirectoryUnavailable);
        }
        Ok(())
    }
    fn create(&self, mode: Mode, phrase: Phrase) -> Result<OpenStore, VaultError> {
        self.note(GateCall::Create(mode));
        if self.store(mode).is_some() {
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
        self.note(GateCall::Opens(mode));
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
    fn forget_directory(&self) {
        self.note(GateCall::ForgetDirectory);
    }
}
impl DuressGuard for MemoryGate {
    fn guard_matches(&self, mode: Mode, phrase: &Phrase) -> bool {
        self.note(GateCall::GuardMatches(mode));
        self.guards(mode, phrase.as_str())
    }
    fn set_guard(&self, mode: Mode, phrase: Option<&Phrase>) -> Result<(), GuardUnsaved> {
        let mut rooms = locked(&self.rooms);
        // El intento consta aunque la escritura falle.
        rooms.journal.push(match phrase {
            Some(_) => GateCall::SetGuard(mode),
            None => GateCall::ClearGuard(mode),
        });
        if rooms.refuse_guard {
            return Err(GuardUnsaved);
        }
        rooms.guards.retain(|(owner, _)| *owner != mode);
        if let Some(phrase) = phrase {
            rooms
                .guards
                .push((mode, Zeroizing::new(phrase.as_str().to_owned())));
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
