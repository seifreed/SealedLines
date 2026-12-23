//! Sesión y expedientes: modo, apertura, lista, borrado y salidas reservadas.
use super::super::{
    LOG_TARGET,
    action::DesktopMode,
    controller::{Controller, Drafting},
    failure::{Failure, UI_STATE, fail, no_mode},
    session::Pending,
    view::{CaseSummary, CaseView, PreviewView, Screen, private_lines, reveal},
};
use sealedlines_app::{
    self as app, OperationId,
    cases::{CaseEntry, OpenedCase},
    retry::RetryPreview,
};
use zeroize::Zeroizing;

/// Caracteres del recibo que identifican un expediente en la lista del lector.
const SHORT_ID: usize = 8;

/// Nombre con el que la lista enseña un expediente: la etiqueta que puso la
/// fuente o, para el lector, el principio de su recibo.
fn summary(entry: CaseEntry) -> CaseSummary {
    let label = entry.label.unwrap_or_else(|| {
        let short: String = entry.id.chars().take(SHORT_ID).collect();
        format!("Recibo {short}…")
    });
    CaseSummary {
        id: entry.id,
        label,
    }
}

impl Controller {
    pub(super) fn interact(&mut self) -> Result<(), Failure> {
        self.vault()?;
        Ok(())
    }
    pub(super) fn go_home(&mut self) -> Result<(), Failure> {
        self.lock();
        self.session.mode = None;
        self.display.screen = Screen::Home {};
        Ok(())
    }
    pub(super) fn lock_store(&mut self) -> Result<(), Failure> {
        self.lock();
        Ok(())
    }
    pub(super) fn select_mode(&mut self, mode: DesktopMode) -> Result<(), Failure> {
        self.lock();
        self.session.mode = Some(mode);
        tracing::info!(
            target: LOG_TARGET,
            event_name = "session.select_mode",
            mode = self.session.mode_token(),
            "Modo seleccionado"
        );
        self.display.screen = Screen::Unlock {
            exists: app::session::store_exists(&*self.adapters.gate, mode.core()),
        };
        Ok(())
    }
    pub(super) fn unlock(
        &mut self,
        phrase: Zeroizing<String>,
        confirmation: Option<Zeroizing<String>>,
    ) -> Result<(), Failure> {
        if self.session.vault.is_some() {
            return Err(fail(UI_STATE, "Bloquea el almacén antes de abrir otro"));
        }
        let mode = self.session.mode.ok_or_else(no_mode)?.core();
        let store = app::session::open_or_create(&*self.adapters.gate, mode, phrase, confirmation)?;
        self.session.vault = Some(store);
        self.display.message = "Almacén abierto. La frase no tiene recuperación remota".into();
        self.list(0)
    }
    pub(super) fn list(&mut self, page: usize) -> Result<(), Failure> {
        self.focus.ticket = None;
        self.focus.current = None;
        let listed = app::cases::list_page(self.vault()?, page)?;
        self.display.screen = Screen::Cases {
            page,
            cases: listed.entries.into_iter().map(summary).collect(),
            has_next: listed.has_next,
        };
        Ok(())
    }
    pub(super) fn open_case(&mut self, id: String) -> Result<(), Failure> {
        let case = match app::cases::open_case(self.vault()?, &id)? {
            OpenedCase::Source { case, outputs } => {
                CaseView::of_source(id.clone(), &case, &outputs)
            }
            OpenedCase::Viewer { case, outputs } => {
                CaseView::of_viewer(id.clone(), &case, &outputs)
            }
        };
        self.focus.current = Some(id);
        self.focus.ticket = None;
        self.display.screen = Screen::Case { case };
        Ok(())
    }
    pub(super) fn delete(&mut self, confirmed: bool) -> Result<(), Failure> {
        let id = self.id()?;
        app::cases::delete_case(self.vault()?, &id, confirmed)?;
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
    pub(super) fn discard(&mut self) -> Result<(), Failure> {
        self.drafting = Drafting::default();
        self.focus.ticket = None;
        self.list(0)
    }
    /// Ofrece el tramo de un expediente ya emitido a otro destinatario.
    pub(super) fn share_again(&mut self) -> Result<(), Failure> {
        self.role(DesktopMode::Source)?;
        let id = self.id()?;
        let rows = app::cases::source_lines(self.vault()?, &id)?;
        self.display.screen = Screen::Draft {
            lines: private_lines(&rows),
        };
        self.drafting.draft = Some(rows);
        self.focus.ticket = None;
        Ok(())
    }
    /// Vuelve a enseñar una salida reservada antes de exportarla otra vez.
    pub(super) fn retry(&mut self, operation_id: OperationId) -> Result<(), Failure> {
        let id = self.id()?;
        let (positions, lines) = match app::retry::preview_retry(self.vault()?, &id, &operation_id)?
        {
            RetryPreview::Request { position } => (vec![position], Vec::new()),
            RetryPreview::Delivery { lines, positions } => {
                let lines = reveal(&lines, |position| positions.contains(&position));
                (positions, lines)
            }
        };
        self.show_ticket(
            Pending::Retry {
                id: id.clone(),
                operation_id,
            },
            PreviewView::of_retry(id, positions, lines),
        );
        Ok(())
    }
}
