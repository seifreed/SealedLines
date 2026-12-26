//! Importación de la fuente: conversación, revisión por páginas, barreras,
//! orden de fecha y tramo aceptado como borrador. Qué invalida a qué, la
//! búsqueda y la paginación son del caso de uso; aquí se piden y se pintan.
use super::super::{
    LOG_TARGET,
    action::{DesktopMode, payload::DialogLabel},
    controller::Controller,
    failure::Failure,
    question::{FileKind, Paused, Progress, Question},
    view::{ImportWarning, RangeBounds, ReviewRow, Screen, private_lines},
};
use sealedlines_protocol::transcript::{Confirmations, DateOrder};
use std::path::PathBuf;

impl Controller {
    /// El almacén abierto admite importar una conversación: es el de la
    /// fuente. La misma regla que la guarda de `Import`, para proyectar
    /// `can_import` en la lista de expedientes, que solo se enseña con un
    /// almacén abierto.
    pub(super) fn can_import(&self) -> bool {
        self.session.mode == Some(DesktopMode::Source)
    }
    /// Importar empieza por preguntar qué conversación: la guarda de la
    /// acción ya exigió el almacén de la fuente.
    pub(super) fn import(filter: DialogLabel) -> Progress {
        Progress::Ask(
            Question::Open {
                kind: FileKind::Transcript,
                filter,
            },
            Paused::Import,
        )
    }
    /// Importa la conversación que la persona eligió, si eligió una.
    pub(super) fn import_chosen(&mut self, chosen: Option<PathBuf>) -> Result<(), Failure> {
        tracing::info!(
            target: LOG_TARGET,
            event_name = "import.started",
            result = if chosen.is_some() {
                "selected"
            } else {
                "cancelled"
            },
            "Importación de una conversación iniciada"
        );
        if let Some(path) = chosen {
            self.drafting.import(&*self.adapters.files, &path)?;
            self.focus.ticket.withdraw();
            self.review_page(0, "")?;
        }
        Ok(())
    }
    pub(super) fn review_page(&mut self, page: usize, query: &str) -> Result<(), Failure> {
        let listed = self.drafting.page(page, query)?;
        let import = listed.session;
        let rows: Vec<_> = listed
            .rows
            .iter()
            .map(|(index, record)| ReviewRow::of(*index, record, import.profile()))
            .collect();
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
            query: query.to_owned(),
            total: import.records().len(),
            profile: import.profile().into(),
            date_order: import.date_order().map(Into::into),
            date_by_person: import.date_order_by_person(),
            date_question: import.date_question(),
            rows,
            has_next: listed.has_next,
            bounds: RangeBounds::of(import),
        };
        Ok(())
    }
    pub(super) fn mark_barrier(&mut self, record: usize) -> Result<(), Failure> {
        self.drafting.mark_barrier(record)?;
        self.review_where_it_was()
    }
    pub(super) fn set_date_order(&mut self, order: DateOrder) -> Result<(), Failure> {
        self.drafting.set_date_order(order)?;
        self.review_where_it_was()
    }
    /// Vuelve a pintar la revisión tras un cambio en la conversación. Con la
    /// conversación aún en revisión no hay ninguna vista de consentimiento a
    /// la espera que retirar: la de una entrega exige el borrador ya
    /// aceptado, y aceptar consume la conversación. Se repinta en la
    /// página y con la búsqueda que la persona tenía delante: marcar una
    /// barrera o fijar el orden de las fechas no cambia cuántos registros
    /// hay ni cuáles casan con la búsqueda, así que la página sigue
    /// existiendo. Si la pantalla no era la revisión, empieza por el
    /// principio.
    fn review_where_it_was(&mut self) -> Result<(), Failure> {
        let (page, query) = match &self.display.screen {
            Screen::Import { page, query, .. } => (*page, query.clone()),
            _ => (0, String::new()),
        };
        self.review_page(page, &query)
    }
    pub(super) fn prepare_range(&mut self, start: usize, end: usize) -> Result<(), Failure> {
        self.focus.ticket.withdraw();
        let review = self.drafting.review_range(start, end)?;
        self.display.screen = Screen::Range {
            lines: private_lines(review.rows()),
            warnings: review.warnings().iter().map(ImportWarning::from).collect(),
        };
        Ok(())
    }
    /// Fija el tramo revisado como borrador. Si el dominio lo rechaza, la
    /// conversación y la revisión siguen en memoria para confirmar de nuevo.
    pub(super) fn accept_range(&mut self, confirmations: Confirmations) -> Result<(), Failure> {
        // El tramo aceptado lo anuncia el dominio, que es quien lo congela.
        let rows = self.drafting.accept(confirmations)?;
        self.display.screen = Screen::Draft {
            lines: private_lines(rows),
        };
        Ok(())
    }
}
