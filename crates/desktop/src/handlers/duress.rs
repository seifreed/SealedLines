//! Coacción y pánico: frase alternativa del modo y borrado de los almacenes.
use super::super::{
    action::{DesktopMode, WipeScope, payload::SetDuress},
    controller::Controller,
    failure::{Failure, no_mode},
    view::{Notice, Screen},
};
use sealedlines_app::session::{self, Wipe};

impl Controller {
    pub(super) fn panic(&mut self, scope: WipeScope, confirmed: bool) -> Result<(), Failure> {
        let current = self.session.mode.map(DesktopMode::core);
        let wipe = Wipe::confirm(scope.core(), current, confirmed)?;
        // Primero se cierra el almacén y se vacía la memoria; después, el disco.
        self.start_over();
        self.session.mode = None;
        self.display.screen = Screen::Home {};
        self.display.notice = None;
        wipe.run(&*self.adapters.vaults)?;
        Ok(())
    }
    pub(super) fn set_duress(&mut self, duress: SetDuress) -> Result<(), Failure> {
        self.require_open()?;
        let mode = self.session.mode.ok_or_else(no_mode)?.core();
        session::configure_duress(
            &*self.adapters.vaults,
            &*self.adapters.vaults,
            mode,
            duress.current,
            duress.phrase,
            &duress.confirmation,
        )?;
        self.display.notice = Some(Notice::DuressSaved);
        Ok(())
    }
    pub(super) fn clear_duress(&mut self) -> Result<(), Failure> {
        self.require_open()?;
        let mode = self.session.mode.ok_or_else(no_mode)?.core();
        session::clear_duress(&*self.adapters.vaults, mode)?;
        self.display.notice = Some(Notice::DuressCleared);
        Ok(())
    }
}
