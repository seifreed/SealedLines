//! Trabajo de la fuente antes de emitir: la conversación importada, el tramo
//! en revisión y el borrador congelado. Solo vive en memoria. Aquí está la
//! regla de qué invalida a qué: volver atrás en un paso descarta los
//! siguientes, y aceptar el tramo suelta la conversación con sus nombres.
use super::{error::AppError, import::read_transcript, ports::ExchangeFiles};
use sealedlines_protocol::{
    FrozenLine,
    transcript::{Confirmations, DateOrder, ImportSession, RangeReview, Record},
};
use std::path::Path;

/// Registros por página de revisión.
pub(crate) const REVIEW_PAGE: usize = 100;

/// Una página de la revisión de la conversación importada.
pub struct ReviewPage<'a> {
    /// La conversación, para lo que la página dice de toda ella.
    pub session: &'a ImportSession,
    /// Registros de la página que casan con la búsqueda, con su índice en
    /// la conversación (desde 0).
    pub rows: Vec<(usize, &'a Record)>,
    /// Hay otra página detrás de esta.
    pub has_next: bool,
}

/// Lo que la fuente tiene entre manos antes de emitir.
#[derive(Default)]
pub struct Drafting {
    /// Conversación importada, con sus nombres.
    import: Option<ImportSession>,
    /// Tramo en revisión.
    range: Option<RangeReview>,
    /// Tramo aceptado, ya sin nombres.
    draft: Option<Vec<FrozenLine>>,
}

/// La búsqueda, ya en minúsculas, aparece en el texto o en la etiqueta. Una
/// búsqueda vacía aparece en cualquier texto.
fn matches(record: &Record, query: &str) -> bool {
    record.text.to_lowercase().contains(query)
        || record
            .label
            .as_ref()
            .is_some_and(|label| label.to_lowercase().contains(query))
}

impl Drafting {
    /// Lee la conversación elegida y empieza de nuevo con ella: lo que
    /// hubiera en revisión o aceptado se descarta. Si no se puede leer, lo
    /// anterior sigue como estaba.
    pub fn import(&mut self, files: &dyn ExchangeFiles, path: &Path) -> Result<(), AppError> {
        let import = read_transcript(files, path)?;
        *self = Self {
            import: Some(import),
            ..Self::default()
        };
        Ok(())
    }
    /// La conversación importada.
    fn session(&self) -> Result<&ImportSession, AppError> {
        self.import.as_ref().ok_or(AppError::NoImport)
    }
    /// La conversación importada, para cambiarla: lo que se revisó con ella
    /// tal como estaba deja de valer.
    fn revise(&mut self) -> Result<&mut ImportSession, AppError> {
        self.range = None;
        self.import.as_mut().ok_or(AppError::NoImport)
    }
    /// Página `page` de los registros que casan con `query`, sin distinguir
    /// mayúsculas, en el texto o en la etiqueta.
    pub fn page(&self, page: usize, query: &str) -> Result<ReviewPage<'_>, AppError> {
        let session = self.session()?;
        let skip = page
            .checked_mul(REVIEW_PAGE)
            .ok_or(AppError::PageOutOfRange)?;
        let query = query.to_lowercase();
        let mut matching = session
            .records()
            .iter()
            .enumerate()
            .filter(|(_, record)| matches(record, &query))
            .skip(skip);
        let rows: Vec<_> = matching.by_ref().take(REVIEW_PAGE).collect();
        // Que quede algún registro dice si hay otra página; no se entrega.
        let has_next = matching.next().is_some();
        Ok(ReviewPage {
            session,
            rows,
            has_next,
        })
    }
    /// Marca un registro como barrera: ningún tramo puede cruzarlo.
    pub fn mark_barrier(&mut self, record: usize) -> Result<(), AppError> {
        Ok(self.revise()?.mark_barrier(record)?)
    }
    /// Fija el orden de las fechas que el archivo no deja deducir.
    pub fn set_date_order(&mut self, order: DateOrder) -> Result<(), AppError> {
        Ok(self.revise()?.set_date_order(order)?)
    }
    /// Prepara la revisión del tramo `start..=end`. El tramo y el borrador
    /// anteriores se descartan aunque este se rechace.
    pub fn review_range(&mut self, start: usize, end: usize) -> Result<&RangeReview, AppError> {
        self.draft = None;
        let review = self.revise()?.review_range(start, end)?;
        Ok(self.range.insert(review))
    }
    /// Fija el tramo revisado como borrador. Aceptado, la conversación con
    /// sus nombres ya no hace falta y se suelta; si el dominio lo rechaza,
    /// conversación y revisión siguen en memoria para confirmar de nuevo.
    pub fn accept(&mut self, confirmations: Confirmations) -> Result<&[FrozenLine], AppError> {
        let review = self.range.as_ref().ok_or(AppError::NoReview)?;
        let rows = self.session()?.accept(review, confirmations)?;
        *self = Self::default();
        Ok(self.draft.insert(rows))
    }
    /// Ofrece a otro destinatario un tramo ya emitido: pasa a ser el
    /// borrador, sin tocar lo demás.
    pub fn offer(&mut self, lines: Vec<FrozenLine>) -> &[FrozenLine] {
        self.draft.insert(lines)
    }
    /// Hay trabajo a medias que solo vive en memoria: una conversación
    /// importada, con su tramo en revisión si lo hay, o un borrador sin
    /// emitir. Un tramo en revisión no existe sin su conversación.
    pub fn in_progress(&self) -> bool {
        self.import.is_some() || self.draft.is_some()
    }
    /// El borrador listo para elegir qué entregar.
    pub fn draft(&self) -> Result<&[FrozenLine], AppError> {
        self.draft.as_deref().ok_or(AppError::NoDraft)
    }
    /// El borrador ya se emitió: deja de estar pendiente.
    pub(crate) fn emitted(&mut self) {
        self.draft = None;
    }
}
