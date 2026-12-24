//! Puerta de los almacenes en disco: uno por modo dentro de una carpeta
//! privada, cada uno con su registro de guarda. Solo ejecuta: cuándo una
//! frase destruye y qué se destruye lo decide `sealedlines_app::session`.
use super::{
    clock::Stopwatch,
    duress, privacy,
    vault::{self, Mode, SourceVault, VaultError, ViewerVault},
};
use sealedlines_app::{
    phrase::Phrase,
    ports::{
        DirectoryUnavailable, DuressGuard, GateSteps, GuardUnsaved, OpenStore, StoreGate,
        UnlockRecord,
    },
};
use std::path::PathBuf;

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
        // Lo que no se puede comprobar (permiso denegado, una ruta que no se
        // resuelve) no se da por ausente: ofrecer crear un almacén donde
        // quizá hay uno sería peor que ofrecer abrirlo y decir que no se
        // pudo.
        self.store(mode).try_exists().unwrap_or(true)
    }
    fn prepare(&self) -> Result<(), DirectoryUnavailable> {
        privacy::private_directory(&self.root).map_err(|_| DirectoryUnavailable)
    }
    fn create(&self, mode: Mode, phrase: Phrase) -> Result<OpenStore, VaultError> {
        let path = self.store(mode);
        Ok(match mode {
            Mode::Source => OpenStore::Source(Box::new(SourceVault::create(&path, phrase)?)),
            Mode::Viewer => OpenStore::Viewer(Box::new(ViewerVault::create(&path, phrase)?)),
        })
    }
    fn unlock(&self, mode: Mode, phrase: Phrase) -> Result<OpenStore, VaultError> {
        let path = self.store(mode);
        Ok(match mode {
            Mode::Source => OpenStore::Source(Box::new(SourceVault::unlock(&path, phrase)?)),
            Mode::Viewer => OpenStore::Viewer(Box::new(ViewerVault::unlock(&path, phrase)?)),
        })
    }
    fn opens(&self, mode: Mode, phrase: &Phrase) -> bool {
        vault::phrase_opens(&self.store(mode), phrase.as_str())
    }
    fn destroy(&self, mode: Mode) -> Result<(), VaultError> {
        duress::destroy_store(&self.store(mode))
    }
    fn forget_directory(&self) {
        // Solo desaparece si queda vacía; lo ajeno no se toca.
        let _ = std::fs::remove_dir(&self.root);
    }
}

impl DuressGuard for VaultGate {
    fn guard_matches(&self, mode: Mode, phrase: &Phrase) -> bool {
        duress::guard_opens(&self.store(mode), phrase)
    }
    fn set_guard(&self, mode: Mode, phrase: Option<&Phrase>) -> Result<(), GuardUnsaved> {
        duress::set_guard(&self.store(mode), phrase)
    }
    fn refresh_guard(&self, mode: Mode) {
        duress::ensure_guard(&self.store(mode));
    }
}

impl UnlockRecord for VaultGate {
    fn as_plain_unlock(&self, mode: Mode, steps: GateSteps<'_>) -> Result<OpenStore, VaultError> {
        let start = Stopwatch::start();
        match duress::silent(steps) {
            Ok(store) => {
                vault::announce_current(mode, start);
                Ok(store)
            }
            // Falle lo que falle, consta lo mismo que una frase que no abre.
            Err(_) => Err(vault::refuse_as_wrong_phrase(mode)),
        }
    }
}

#[cfg(test)]
mod tests;
