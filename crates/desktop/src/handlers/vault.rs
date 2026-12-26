//! Sesión y expedientes: modo, apertura, lista, borrado y salidas reservadas.
use super::super::{
    LOG_TARGET,
    action::DesktopMode,
    controller::Controller,
    failure::{Failure, UI_STATE, fail, no_mode},
    ids,
    session::Pending,
    view::{
        CaseSummary, CaseView, Notice, PreviewView, Refusal, Screen, private_lines, shown_lines,
    },
};
use sealedlines_app::{
    self as app, OperationId,
    cases::{AnyCase, CaseEntry, OpenedCase},
    drafting::Drafting,
    retry::RetryPreview,
    session::Access,
};
use zeroize::Zeroizing;

/// Caracteres del recibo que identifican un expediente en la lista del lector.
const SHORT_ID: usize = 8;

/// Un expediente en la lista: la etiqueta que puso la fuente, si la hay, y
/// el principio del recibo con el que la interfaz nombra los que no tienen.
fn summary(entry: CaseEntry) -> CaseSummary {
    CaseSummary {
        short_id: entry.id.chars().take(SHORT_ID).collect(),
        id: entry.id,
        label: entry.label,
    }
}

impl Controller {
    pub(super) fn go_home(&mut self) -> Result<(), Failure> {
        self.start_over(None);
        Ok(())
    }
    pub(super) fn lock_store(&mut self) -> Result<(), Failure> {
        self.start_over(self.session.mode);
        Ok(())
    }
    pub(super) fn select_mode(&mut self, mode: DesktopMode) -> Result<(), Failure> {
        self.start_over(Some(mode));
        tracing::info!(
            target: LOG_TARGET,
            event_name = "session.select_mode",
            mode = self.session.mode_token(),
            "Modo seleccionado"
        );
        Ok(())
    }
    pub(super) fn unlock(
        &mut self,
        phrase: Zeroizing<String>,
        confirmation: Option<Zeroizing<String>>,
    ) -> Result<(), Failure> {
        if self.session.vault.is_some() {
            return Err(fail(UI_STATE, Refusal::LockFirst));
        }
        let mode = self.session.mode.ok_or_else(no_mode)?.core();
        let access = Access::over(&*self.adapters.vaults, &*self.adapters.watch);
        let store = app::session::open_or_create(&access, mode, phrase, confirmation)?;
        self.session.vault = Some(store);
        self.display.notice = Some(Notice::VaultOpen);
        self.list(0)
    }
    pub(super) fn list(&mut self, page: usize) -> Result<(), Failure> {
        let cases = self.cases_page(page)?;
        self.show_cases(cases);
        Ok(())
    }
    /// La pantalla de una página de la lista de expedientes. Solo lee: si el
    /// almacén no responde, lo que la persona tenía delante sigue como
    /// estaba.
    fn cases_page(&mut self, page: usize) -> Result<Screen, Failure> {
        let listed = app::cases::list_page(self.index()?, page)?;
        Ok(Screen::Cases {
            page,
            cases: listed.entries.into_iter().map(summary).collect(),
            has_next: listed.has_next,
            can_import: self.can_import(),
        })
    }
    /// Deja la lista en pantalla: ya no hay expediente abierto ni vista de
    /// consentimiento a la espera.
    fn show_cases(&mut self, cases: Screen) {
        self.focus.ticket.withdraw();
        self.focus.current = None;
        self.display.screen = cases;
    }
    /// Carga el expediente `id` del almacén y lo enseña.
    pub(super) fn open_case(&mut self, id: String) -> Result<(), Failure> {
        let opened = app::cases::open_case(&self.store()?.any(), &id)?;
        self.show_opened(opened);
        Ok(())
    }
    /// Enseña un expediente que esta acción ya restauró, o acaba de guardar,
    /// sin cargarlo otra vez: del almacén solo se leen sus salidas. Cada
    /// acción restaura el expediente, con toda su verificación, una vez.
    pub(super) fn show_case(&mut self, case: impl Into<AnyCase>) -> Result<(), Failure> {
        let opened = app::cases::opened(self.index()?, case.into())?;
        self.show_opened(opened);
        Ok(())
    }
    /// Deja en pantalla un expediente ya restaurado, como el abierto.
    fn show_opened(&mut self, opened: OpenedCase) {
        let case = match opened {
            OpenedCase::Source { case, outputs } => {
                CaseView::of_source(case.receipt_id().to_owned(), &case, &outputs)
            }
            OpenedCase::Viewer { case, outputs } => {
                CaseView::of_viewer(case.receipt_id().to_owned(), &case, &outputs)
            }
        };
        self.focus.current = Some(case.receipt_id.clone());
        self.focus.ticket.withdraw();
        self.display.screen = Screen::Case { case };
    }
    pub(super) fn delete(&mut self, confirmed: bool) -> Result<(), Failure> {
        let id = self.id()?;
        // El borrado lo anuncia quien lo hace: el almacén.
        app::cases::delete_case(self.index()?, &id, confirmed)?;
        self.display.notice = Some(Notice::CaseRemoved);
        self.list(0)
    }
    /// Descarta el trabajo a medias y vuelve a la lista. La lista se lee
    /// antes de tirar nada: si no se puede, el borrador sigue detrás de la
    /// pantalla que lo enseña.
    pub(super) fn discard(&mut self) -> Result<(), Failure> {
        let cases = self.cases_page(0)?;
        self.drafting = Drafting::default();
        self.show_cases(cases);
        Ok(())
    }
    /// Ofrece el tramo de un expediente ya emitido a otro destinatario. La
    /// guarda de la acción ya comprobó que no hay otro trabajo a medias: el
    /// borrador que se ofrece no sustituye a ninguno.
    pub(super) fn share_again(&mut self) -> Result<(), Failure> {
        let id = self.id()?;
        let rows = app::cases::source_lines(self.source()?, &id)?;
        self.display.screen = Screen::Draft {
            lines: private_lines(self.drafting.offer(rows)),
        };
        self.focus.ticket.withdraw();
        Ok(())
    }
    /// Vuelve a enseñar una salida reservada antes de exportarla otra vez.
    pub(super) fn retry(&mut self, operation_id: OperationId) -> Result<(), Failure> {
        let id = self.id()?;
        let preview = app::retry::preview_retry(&self.store()?.any(), &id, &operation_id)?;
        let mode = self.session.mode.ok_or_else(no_mode)?.core();
        let output = operation_id.kind(mode).into();
        let (positions, lines) = match preview {
            RetryPreview::Request { position } => (vec![position], Vec::new()),
            RetryPreview::Delivery { lines, positions } => (positions, shown_lines(lines)),
        };
        self.show_ticket(
            Pending::Retry {
                id: id.clone(),
                operation_id,
            },
            PreviewView::of_retry(ids::ticket_id(), id, output, positions, lines),
        );
        Ok(())
    }
}
