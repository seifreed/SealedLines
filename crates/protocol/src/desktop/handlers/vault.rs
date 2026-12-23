//! Sesión y almacén: modo, apertura, lista de expedientes y borrado.
use super::super::{
    LOG_TARGET,
    action::DesktopMode,
    controller::{Controller, Drafting},
    failure::{Failure, UI_CONFIRMATION, UI_DIRECTORY, UI_STATE, fail, no_mode},
    view::{CaseSummary, CaseView, Screen},
};
use crate::{
    store::duress,
    store::vault::{Mode, Vault},
};
use std::path::Path;
use zeroize::Zeroizing;

/// Caracteres del recibo que identifican un expediente en la lista del lector.
const SHORT_ID: usize = 8;

impl Controller {
    pub(in crate::desktop) fn interact(&mut self) -> Result<(), Failure> {
        self.vault()?;
        Ok(())
    }
    pub(in crate::desktop) fn go_home(&mut self) -> Result<(), Failure> {
        self.lock();
        self.session.mode = None;
        self.display.screen = Screen::Home {};
        Ok(())
    }
    pub(in crate::desktop) fn lock_store(&mut self) -> Result<(), Failure> {
        self.lock();
        Ok(())
    }
    pub(in crate::desktop) fn select_mode(&mut self, mode: DesktopMode) -> Result<(), Failure> {
        self.lock();
        self.session.mode = Some(mode);
        tracing::info!(
            target: LOG_TARGET,
            event_name = "session.select_mode",
            mode = self.session.mode_token(),
            "Modo seleccionado"
        );
        self.display.screen = Screen::Unlock {
            exists: self.session.path()?.exists(),
        };
        Ok(())
    }
    pub(in crate::desktop) fn unlock(
        &mut self,
        phrase: String,
        confirmation: Option<String>,
    ) -> Result<(), Failure> {
        let phrase = Zeroizing::new(phrase);
        let confirmation = confirmation.map(Zeroizing::new);
        if self.session.vault.is_some() {
            return Err(fail(UI_STATE, "Bloquea el almacén antes de abrir otro"));
        }
        crate::store::privacy::directory(&self.session.root)
            .map_err(|_| fail(UI_DIRECTORY, "No se puede preparar el directorio privado"))?;
        let path = self.session.path()?;
        let mode = self.session.mode.ok_or_else(no_mode)?.core();
        tracing::debug!(
            target: LOG_TARGET,
            event_name = "vault.unlock_requested",
            mode = self.session.mode_token(),
            step = if path.exists() { "unlock" } else { "create" },
            "Apertura del almacén solicitada"
        );
        self.session.vault = Some(if path.exists() {
            duress::unlock(&self.session.root, mode, phrase)?
        } else {
            create_store(&path, mode, phrase, confirmation)?
        });
        self.display.message = "Almacén abierto. La frase no tiene recuperación remota".into();
        self.list(0)
    }
    pub(in crate::desktop) fn list(&mut self, page: usize) -> Result<(), Failure> {
        self.focus.ticket = None;
        self.focus.current = None;
        let mode = self.session.mode;
        let vault = self.vault()?;
        let mut cases = Vec::new();
        for id in vault.list_cases(page)? {
            let label = if mode == Some(DesktopMode::Source) {
                vault.load_source(&id)?.recipient_label().to_owned()
            } else {
                format!("Recibo {}…", &id[..SHORT_ID])
            };
            cases.push(CaseSummary { id, label });
        }
        self.display.screen = Screen::Cases { page, cases };
        Ok(())
    }
    pub(in crate::desktop) fn open_case(&mut self, id: String) -> Result<(), Failure> {
        let mode = self.session.mode;
        let vault = self.vault()?;
        let operations = vault.operations(&id)?;
        let case = if mode == Some(DesktopMode::Source) {
            let source = vault.load_source(&id)?;
            CaseView::of_source(id.clone(), &source, operations)
        } else {
            let viewer = vault.load_viewer(&id)?;
            CaseView::of_viewer(id.clone(), &viewer, operations)
        };
        self.focus.current = Some(id);
        self.focus.ticket = None;
        self.display.screen = Screen::Case { case };
        Ok(())
    }
    pub(in crate::desktop) fn delete(&mut self, confirmed: bool) -> Result<(), Failure> {
        let id = self.id()?;
        self.vault()?.delete_case(&id, confirmed)?;
        // El almacén anuncia el borrado real; aquí solo el paso de la vista.
        tracing::debug!(
            target: LOG_TARGET,
            event_name = "case.deleted",
            confirmed,
            "Expediente eliminado de este almacén"
        );
        self.display.message = "Expediente eliminado solo de este almacén. Las copias compartidas permanecen fuera de tu control".into();
        self.list(0)
    }
    pub(in crate::desktop) fn discard(&mut self) -> Result<(), Failure> {
        self.drafting = Drafting::default();
        self.focus.ticket = None;
        self.list(0)
    }
}

/// Crea el almacén del modo: exige la frase repetida.
fn create_store(
    path: &Path,
    mode: Mode,
    phrase: Zeroizing<String>,
    confirmation: Option<Zeroizing<String>>,
) -> Result<Vault, Failure> {
    let vault = Vault::create(
        path,
        mode,
        phrase,
        confirmation
            .ok_or_else(|| fail(UI_CONFIRMATION, "Repite la frase para crear el almacén"))?,
    )?;
    // Si falla, el almacén funciona igual y el registro se
    // repone en el siguiente desbloqueo.
    let _ = duress::clear(path);
    Ok(vault)
}
