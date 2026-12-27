//! Archivos en memoria.
use super::locked;
use crate::ports::{ExchangeFiles, ReadFailure, ReadStep, WriteFailure, WriteStep};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};

/// Estado de los archivos en memoria.
#[derive(Default)]
struct Disk {
    files: BTreeMap<PathBuf, Vec<u8>>,
    /// Fallo que devolverá la próxima escritura.
    next_write: Option<WriteFailure>,
    /// La próxima escritura deja el archivo con su nombre y falla al
    /// confirmarlo, con este error.
    next_unconfirmed: Option<std::io::ErrorKind>,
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
    /// La próxima escritura publica el archivo y falla después, al
    /// confirmarlo: el nombre queda ocupado con los bytes y quien escribe
    /// recibe un fallo en [`WriteStep::Confirm`]. El puerto lo permite: solo
    /// promete que no sustituye nada y que un `Ok` está confirmado.
    pub fn publish_unconfirmed_next(&self, kind: std::io::ErrorKind) {
        locked(&self.disk).next_unconfirmed = Some(kind);
    }
    /// Cuántos archivos hay escritos.
    pub fn count(&self) -> usize {
        locked(&self.disk).files.len()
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
        if let Some(kind) = disk.next_unconfirmed.take() {
            return Err(WriteFailure {
                step: WriteStep::Confirm,
                kind,
            });
        }
        Ok(())
    }
    fn is_taken(&self, path: &Path) -> bool {
        locked(&self.disk).files.contains_key(path)
    }
}
