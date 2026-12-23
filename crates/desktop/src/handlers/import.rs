//! Importación de la fuente: conversación, revisión por páginas, barreras,
//! orden de fecha y tramo aceptado como borrador.
use super::super::{
    LOG_TARGET,
    action::DesktopMode,
    controller::{Controller, Dialogs, FileKind},
    failure::{Failure, UI_INPUT, UI_STATE, fail, no_import},
    routing::ImportAction,
    view::{ReviewRow, Screen, private_lines, warning},
};
use sealedlines_app as app;
use sealedlines_protocol::transcript::{Confirmations, DateOrder, Record};

/// Registros por página de revisión.
const REVIEW_PAGE: usize = 100;

/// La búsqueda, ya en minúsculas, aparece en el texto o en la etiqueta.
fn matches(record: &Record, query: &str) -> bool {
    query.is_empty()
        || record.text.to_lowercase().contains(query)
        || record
            .label
            .as_ref()
            .is_some_and(|l| l.to_lowercase().contains(query))
}

impl Controller {
    pub(crate) fn handle_import(
        &mut self,
        action: ImportAction,
        dialogs: &dyn Dialogs,
    ) -> Result<(), Failure> {
        match action {
            ImportAction::Import => self.import(dialogs),
            ImportAction::ReviewPage { page, query } => self.review_page(page, &query),
            ImportAction::MarkBarrier { record } => self.mark_barrier(record),
            ImportAction::SetDateOrder(order) => self.set_date_order(order),
            ImportAction::PrepareRange { start, end } => self.prepare_range(start, end),
            ImportAction::AcceptRange(confirmations) => self.accept_range(confirmations),
        }
    }
    fn import(&mut self, dialogs: &dyn Dialogs) -> Result<(), Failure> {
        self.role(DesktopMode::Source)?;
        let path = dialogs.open(FileKind::Transcript);
        tracing::info!(
            target: LOG_TARGET,
            event_name = "import.started",
            result = if path.is_some() {
                "selected"
            } else {
                "cancelled"
            },
            "Importación de una conversación iniciada"
        );
        self.vault()?;
        if let Some(path) = path {
            let import = app::import::read_transcript(&*self.adapters.files, &path)?;
            self.drafting.import = Some(import);
            self.drafting.range = None;
            self.drafting.draft = None;
            self.focus.ticket = None;
            self.review_page(0, "")?;
        }
        Ok(())
    }
    fn review_page(&mut self, page: usize, query: &str) -> Result<(), Failure> {
        self.role(DesktopMode::Source)?;
        let import = self.drafting.import.as_ref().ok_or_else(no_import)?;
        let skip = page
            .checked_mul(REVIEW_PAGE)
            .ok_or_else(|| fail(UI_INPUT, "Página fuera de límites"))?;
        let query = query.to_lowercase();
        let mut rows = import
            .records()
            .iter()
            .enumerate()
            .filter(|(_, record)| matches(record, &query))
            .skip(skip)
            // Un registro de más dice si hay otra página; no se proyecta.
            .take(REVIEW_PAGE + 1)
            .map(|(index, record)| ReviewRow::of(index, record, import.profile()))
            .collect::<Vec<_>>();
        let has_next = rows.len() > REVIEW_PAGE;
        rows.truncate(REVIEW_PAGE);
        // La búsqueda no se registra: solo la página y cuántas filas devuelve.
        tracing::trace!(
            target: LOG_TARGET,
            event_name = "import.review_page",
            page,
            count = rows.len(),
            "Página de revisión preparada"
        );
        self.display.screen = Screen::Import {
            page,
            total: import.records().len(),
            profile: import.profile().into(),
            date_order: import.date_order().map(Into::into),
            date_by_person: import.date_order_by_person(),
            date_question: import.date_question(),
            rows,
            has_next,
        };
        Ok(())
    }
    fn mark_barrier(&mut self, record: usize) -> Result<(), Failure> {
        self.role(DesktopMode::Source)?;
        self.drafting
            .import
            .as_mut()
            .ok_or_else(no_import)?
            .mark_barrier(record)?;
        self.drafting.range = None;
        self.focus.ticket = None;
        self.review_page(0, "")
    }
    fn set_date_order(&mut self, order: DateOrder) -> Result<(), Failure> {
        self.role(DesktopMode::Source)?;
        self.drafting
            .import
            .as_mut()
            .ok_or_else(no_import)?
            .set_date_order(order)?;
        self.drafting.range = None;
        self.focus.ticket = None;
        self.review_page(0, "")
    }
    fn prepare_range(&mut self, start: usize, end: usize) -> Result<(), Failure> {
        self.role(DesktopMode::Source)?;
        self.drafting.range = None;
        self.focus.ticket = None;
        self.drafting.draft = None;
        let review = self
            .drafting
            .import
            .as_mut()
            .ok_or_else(no_import)?
            .review_range(start, end)?;
        self.display.screen = Screen::Range {
            lines: private_lines(review.rows()),
            warnings: review.warnings().iter().map(warning).collect(),
        };
        self.drafting.range = Some(review);
        Ok(())
    }
    /// Fija el tramo revisado como borrador. Si el dominio lo rechaza, la
    /// conversación y la revisión siguen en memoria para confirmar de nuevo.
    fn accept_range(&mut self, confirmations: Confirmations) -> Result<(), Failure> {
        self.role(DesktopMode::Source)?;
        let review = self
            .drafting
            .range
            .as_ref()
            .ok_or_else(|| fail(UI_STATE, "Revisa el tramo"))?;
        let import = self.drafting.import.as_ref().ok_or_else(no_import)?;
        let rows = import.accept(review, confirmations)?;
        // Aceptado: la conversación con nombres ya no hace falta.
        self.drafting.range = None;
        self.drafting.import = None;
        tracing::info!(
            target: LOG_TARGET,
            event_name = "import.range_accepted",
            rows = rows.len(),
            "Tramo aceptado y congelado como borrador"
        );
        self.display.screen = Screen::Draft {
            lines: private_lines(&rows),
        };
        self.drafting.draft = Some(rows);
        Ok(())
    }
}
