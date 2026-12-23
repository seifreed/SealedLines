//! Puerta de los almacenes en disco: uno por modo dentro de una carpeta
//! privada, cada uno con su registro de guarda.
use super::{
    duress, privacy,
    vault::{Mode, Vault, VaultError},
};
use sealedlines_app::{
    DuressError,
    ports::{DirectoryUnavailable, OpenStore, StoreGate},
};
use std::path::PathBuf;
use zeroize::Zeroizing;

/// Almacenes SQLCipher bajo una carpeta de datos.
pub struct VaultGate {
    root: PathBuf,
}

impl VaultGate {
    /// `root` es la carpeta privada donde viven los almacenes.
    pub fn new(root: PathBuf) -> Self {
        Self { root }
    }
    /// Ruta del almacén de un modo.
    fn store(&self, mode: Mode) -> PathBuf {
        self.root.join(duress::store_name(mode))
    }
}

impl StoreGate for VaultGate {
    fn exists(&self, mode: Mode) -> bool {
        self.store(mode).exists()
    }
    fn prepare(&self) -> Result<(), DirectoryUnavailable> {
        privacy::private_directory(&self.root).map_err(|_| DirectoryUnavailable)
    }
    fn create(
        &self,
        mode: Mode,
        phrase: Zeroizing<String>,
        confirmation: Zeroizing<String>,
    ) -> Result<OpenStore, VaultError> {
        let path = self.store(mode);
        let vault = Vault::create(&path, mode, phrase, confirmation)?;
        // Si falla, el almacén funciona igual y el registro se repone en el
        // siguiente desbloqueo.
        let _ = duress::clear(&path);
        Ok(Box::new(vault))
    }
    fn unlock(&self, mode: Mode, phrase: Zeroizing<String>) -> Result<OpenStore, VaultError> {
        Ok(Box::new(duress::unlock(&self.root, mode, phrase)?))
    }
    fn configure_duress(
        &self,
        mode: Mode,
        current: &Zeroizing<String>,
        phrase: &Zeroizing<String>,
        confirmation: &Zeroizing<String>,
    ) -> Result<(), DuressError> {
        duress::configure(&self.store(mode), current, phrase, confirmation)
    }
    fn clear_duress(&self, mode: Mode) -> Result<(), DuressError> {
        duress::clear(&self.store(mode))
    }
    fn destroy(&self, modes: &[Mode]) -> Result<(), VaultError> {
        let mut outcome = Ok(());
        for mode in modes {
            match duress::destroy_store(&self.store(*mode)) {
                Ok(()) => {}
                Err(VaultError::WipeResidue) if outcome.is_err() => {}
                Err(error) => outcome = Err(error),
            }
        }
        outcome
    }
    fn forget_directory(&self) {
        // Solo desaparece si queda vacía; lo ajeno no se toca.
        let _ = std::fs::remove_dir(&self.root);
    }
}
