//! Coacción y pánico: frase alternativa del modo y borrado de los almacenes.
use super::super::{
    LOG_TARGET,
    action::WipeScope,
    controller::Controller,
    failure::{Failure, UI_CONFIRMATION, fail, no_mode},
    view::Screen,
};
use crate::{
    store::duress,
    store::vault::{Mode, VaultError},
};
use std::path::Path;
use zeroize::Zeroizing;

/// Destruye cada almacén. Sigue con los demás si uno falla y devuelve el
/// fallo más grave, que es el que decide el aviso.
fn destroy_stores(root: &Path, targets: Vec<Mode>) -> Result<(), VaultError> {
    let mut outcome = Ok(());
    for target in targets {
        match duress::destroy_store(&root.join(duress::store_name(target))) {
            Ok(()) => {}
            Err(VaultError::WipeResidue) if outcome.is_err() => {}
            Err(error) => outcome = Err(error),
        }
    }
    outcome
}

impl Controller {
    pub(in crate::desktop) fn panic(
        &mut self,
        scope: WipeScope,
        confirmed: bool,
    ) -> Result<(), Failure> {
        if !confirmed {
            tracing::warn!(
                target: LOG_TARGET,
                event_name = "vault.wipe_refused",
                confirmed,
                "Borrado de pánico sin confirmación: no se ha borrado nada"
            );
            return Err(fail(UI_CONFIRMATION, "Confirma el borrado para continuar"));
        }
        let targets = match scope {
            WipeScope::All => duress::MODES.to_vec(),
            WipeScope::Current => vec![self.session.mode.ok_or_else(no_mode)?.core()],
        };
        // Primero se cierra el almacén y se vacía la memoria; después, el disco.
        self.lock();
        self.session.mode = None;
        self.display.screen = Screen::Home {};
        self.display.message.clear();
        destroy_stores(&self.session.root, targets)?;
        if scope == WipeScope::All {
            // Solo desaparece si queda vacía; lo ajeno no se toca.
            let _ = std::fs::remove_dir(&self.session.root);
        }
        tracing::info!(
            target: LOG_TARGET,
            event_name = "vault.wiped",
            "Borrado de pánico completado"
        );
        Ok(())
    }
    pub(in crate::desktop) fn set_duress(
        &mut self,
        current: String,
        phrase: String,
        confirmation: String,
    ) -> Result<(), Failure> {
        let current = Zeroizing::new(current);
        let phrase = Zeroizing::new(phrase);
        let confirmation = Zeroizing::new(confirmation);
        self.vault()?;
        duress::configure(&self.session.path()?, &current, &phrase, &confirmation)?;
        self.display.message = "Frase de coacción guardada. Si alguien te obliga a abrir este modo, escríbela en lugar de la tuya".into();
        Ok(())
    }
    pub(in crate::desktop) fn clear_duress(&mut self) -> Result<(), Failure> {
        self.vault()?;
        duress::clear(&self.session.path()?)?;
        self.display.message = "Este modo ya no tiene frase de coacción".into();
        Ok(())
    }
}
