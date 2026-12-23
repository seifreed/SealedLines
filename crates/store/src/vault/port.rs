//! El almacén cifrado como puerto de la aplicación.
use super::{Mode, Vault, VaultError};
use sealedlines_app::ports::CaseStore;
use sealedlines_protocol::{SourceCase, ViewerCase};

impl CaseStore for Vault {
    fn mode(&self) -> Mode {
        Self::mode(self)
    }
    fn require(&self, mode: Mode) -> Result<(), VaultError> {
        Self::require(self, mode)
    }
    fn list_cases(&self, page: usize) -> Result<Vec<String>, VaultError> {
        Self::list_cases(self, page)
    }
    fn contains_case(&self, id: &str) -> Result<bool, VaultError> {
        Self::contains_case(self, id)
    }
    fn load_source(&self, id: &str) -> Result<SourceCase, VaultError> {
        Self::load_source(self, id)
    }
    fn load_viewer(&self, id: &str) -> Result<ViewerCase, VaultError> {
        Self::load_viewer(self, id)
    }
    fn save_source(&mut self, case: &SourceCase) -> Result<(), VaultError> {
        Self::save_source(self, case)
    }
    fn save_viewer(&mut self, case: &ViewerCase) -> Result<(), VaultError> {
        Self::save_viewer(self, case)
    }
    fn delete_case(&mut self, id: &str, confirmed: bool) -> Result<(), VaultError> {
        Self::delete_case(self, id, confirmed)
    }
    fn reserve_source(
        &mut self,
        case: &SourceCase,
        request: Option<&str>,
    ) -> Result<String, VaultError> {
        Self::reserve_source(self, case, request)
    }
    fn reserve_request(&mut self, case: &ViewerCase, position: u16) -> Result<String, VaultError> {
        Self::reserve_request(self, case, position)
    }
    fn outbox(&self, id: &str, operation: &str) -> Result<Vec<u8>, VaultError> {
        Self::outbox(self, id, operation)
    }
    fn mark_written(&mut self, id: &str, operation: &str) -> Result<(), VaultError> {
        Self::mark_written(self, id, operation)
    }
    fn operations(&self, id: &str) -> Result<Vec<(String, bool)>, VaultError> {
        Self::operations(self, id)
    }
}
