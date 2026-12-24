//! Almacén en memoria.
use super::locked;
use crate::{
    Mode, OperationId, Reservation, ReservedOutput, VaultError,
    ports::{CASES_PER_PAGE, CaseEntry, CaseIndex, OpenStore, SourceStore, ViewerStore},
};
use sealedlines_protocol::{SourceCase, ViewerCase};
use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex},
};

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
