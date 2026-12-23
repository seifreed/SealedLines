//! Coacción y pánico: frase alternativa del modo y borrado de los almacenes.
use super::super::{
    action::{DesktopMode, WipeScope},
    controller::Controller,
    failure::{Failure, no_mode},
    view::Screen,
};
use sealedlines_app::session::{self, Wipe};
use zeroize::Zeroizing;

impl Controller {
    pub(super) fn panic(&mut self, scope: WipeScope, confirmed: bool) -> Result<(), Failure> {
        let current = self.session.mode.map(DesktopMode::core);
        let wipe = Wipe::confirm(scope.core(), current, confirmed)?;
        // Primero se cierra el almacén y se vacía la memoria; después, el disco.
        self.lock();
        self.session.mode = None;
        self.display.screen = Screen::Home {};
        self.display.message.clear();
        wipe.run(&*self.adapters.gate)?;
        Ok(())
    }
    pub(super) fn set_duress(
        &mut self,
        current: &Zeroizing<String>,
        phrase: &Zeroizing<String>,
        confirmation: &Zeroizing<String>,
    ) -> Result<(), Failure> {
        self.vault()?;
        let mode = self.session.mode.ok_or_else(no_mode)?.core();
        session::configure_duress(&*self.adapters.gate, mode, current, phrase, confirmation)?;
        self.display.message = "Frase de coacción guardada. Si alguien te obliga a abrir este modo, escríbela en lugar de la tuya".into();
        Ok(())
    }
    pub(super) fn clear_duress(&mut self) -> Result<(), Failure> {
        self.vault()?;
        let mode = self.session.mode.ok_or_else(no_mode)?.core();
        session::clear_duress(&*self.adapters.gate, mode)?;
        self.display.message = "Este modo ya no tiene frase de coacción".into();
        Ok(())
    }
}
