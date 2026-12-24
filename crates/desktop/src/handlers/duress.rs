//! Coacción y pánico: frase alternativa del modo y borrado de los almacenes.
use super::super::{
    action::{DesktopMode, WipeScope, payload::SetDuress},
    controller::Controller,
    failure::{Failure, no_mode},
    view::Notice,
};
use sealedlines_app::{
    Mode,
    session::{self, Wipe},
};

/// Lo que un borrado de pánico confirmado dejó sin destruir. Dura lo que el
/// proceso, o hasta que otro borrado que lo abarque termine bien: mientras
/// tanto toda proyección lo dice ([`Notice::WipeUnfinished`]), la pida quien
/// la pida. Así la persona se entera aunque la respuesta del borrado fallido
/// no llegue a pintarse, porque la sesión se revocó a la vez o porque pidió
/// otra cosa antes de leerla (decisión 0043).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Unwiped {
    /// El almacén de un modo.
    One(Mode),
    /// Los de los dos modos, o su carpeta.
    Every,
}
impl Unwiped {
    /// Lo que borra un borrado de alcance `scope` pedido con el modo `current`.
    fn target(scope: WipeScope, current: Option<Mode>) -> Self {
        match (scope, current) {
            (WipeScope::Current, Some(mode)) => Self::One(mode),
            // Sin modo, el borrado del modo actual se rechaza antes de tocar
            // nada y no llega aquí.
            (WipeScope::Current, None) | (WipeScope::All, _) => Self::Every,
        }
    }
    /// Lo que queda pendiente cuando falla el borrado de `target` y ya
    /// constaba `pending`.
    fn after_failure(pending: Option<Self>, target: Self) -> Option<Self> {
        match pending {
            None => Some(target),
            Some(pending) if pending == target => Some(target),
            Some(_) => Some(Self::Every),
        }
    }
    /// Lo que queda pendiente cuando el borrado de `target` termina bien.
    /// Borrar un solo modo no salda el borrado fallido del otro ni el de todo.
    fn after_success(pending: Option<Self>, target: Self) -> Option<Self> {
        pending.filter(|pending| target != Self::Every && *pending != target)
    }
}

impl Controller {
    pub(super) fn panic(&mut self, scope: WipeScope, confirmed: bool) -> Result<(), Failure> {
        let current = self.session.mode.map(DesktopMode::core);
        let wipe = Wipe::confirm(scope.core(), current, confirmed)?;
        let target = Unwiped::target(scope, current);
        // Primero se cierra el almacén y se vacía la memoria; después, el disco.
        self.start_over(None);
        self.display.notice = None;
        match wipe.run(&*self.adapters.vaults) {
            Ok(()) => {
                self.unwiped = Unwiped::after_success(self.unwiped, target);
                Ok(())
            }
            Err(error) => {
                self.unwiped = Unwiped::after_failure(self.unwiped, target);
                Err(error.into())
            }
        }
    }
    pub(super) fn set_duress(&mut self, duress: SetDuress) -> Result<(), Failure> {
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
        let mode = self.session.mode.ok_or_else(no_mode)?.core();
        session::clear_duress(&*self.adapters.vaults, mode)?;
        self.display.notice = Some(Notice::DuressCleared);
        Ok(())
    }
}
