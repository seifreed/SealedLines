//! Revisión y aceptación de un tramo continuo: barreras, alias y avisos.
use super::{ImportError, ImportSession, LOG_TARGET, Record, Warning};
use crate::{
    FrozenLine,
    limits::{LINE_LIMIT, PARTICIPANT_LIMIT},
};
use std::collections::BTreeMap;
use unicode_normalization::UnicodeNormalization;

/// Letra del primer participante de un tramo.
const FIRST_ALIAS: u8 = b'A';

/// Tramo elegido, ya con alias, pendiente de que la persona lo acepte.
pub struct RangeReview {
    session: uuid::Uuid,
    revision: u64,
    participants: usize,
    rows: Vec<FrozenLine>,
    warnings: Vec<Warning>,
}
impl RangeReview {
    /// Mensajes del tramo con alias en lugar de etiquetas.
    pub fn rows(&self) -> &[FrozenLine] {
        &self.rows
    }
    /// Avisos que la persona debe aceptar antes de fijar el tramo.
    pub fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Un tramo ya sin etiquetas: filas con alias y avisos reunidos.
struct Frozen {
    participants: usize,
    rows: Vec<FrozenLine>,
    warnings: Vec<Warning>,
}

impl ImportSession {
    /// Marca a mano un registro (desde 1) como barrera: ningún tramo lo cruza.
    pub fn mark_barrier(&mut self, record: usize) -> Result<(), ImportError> {
        let Some(target) = record
            .checked_sub(1)
            .and_then(|index| self.records.get_mut(index))
        else {
            tracing::warn!(
                target: LOG_TARGET,
                event_name = "import.barrier_rejected",
                error_code = ImportError::Range.code(),
                "Marca de barrera fuera del archivo"
            );
            return Err(ImportError::Range);
        };
        target.manual_barrier = true;
        self.revision += 1;
        tracing::debug!(
            target: LOG_TARGET,
            event_name = "import.barrier_marked",
            revision = self.revision,
            "Barrera manual marcada"
        );
        Ok(())
    }
    /// Prepara la revisión del tramo entre dos registros, ambos incluidos.
    pub fn review_range(&mut self, start: usize, end: usize) -> Result<RangeReview, ImportError> {
        // Los extremos sitúan mensajes: solo se registran recuentos.
        match self.review_inner(start, end) {
            Ok(review) => {
                tracing::debug!(
                    target: LOG_TARGET,
                    event_name = "import.range_reviewed",
                    rows = review.rows.len(),
                    participants = review.participants,
                    warnings = review.warnings.len(),
                    revision = review.revision,
                    "Tramo preparado para revisión"
                );
                Ok(review)
            }
            Err(error) => {
                tracing::warn!(
                    target: LOG_TARGET,
                    event_name = "import.range_rejected",
                    error_code = error.code(),
                    "Tramo rechazado"
                );
                Err(error)
            }
        }
    }
    fn review_inner(&mut self, start: usize, end: usize) -> Result<RangeReview, ImportError> {
        if self.order.is_none() {
            return Err(ImportError::DateOrder);
        }
        if start == 0 || end < start || end - start >= LINE_LIMIT || end > self.records.len() {
            return Err(ImportError::Range);
        }
        if self.last_range != Some((start, end)) {
            self.revision += 1;
            self.last_range = Some((start, end));
        }
        let frozen = freeze(&self.records[start - 1..end])?;
        Ok(RangeReview {
            session: self.id,
            revision: self.revision,
            participants: frozen.participants,
            rows: frozen.rows,
            warnings: frozen.warnings,
        })
    }
    /// Consume la instantánea: el resultado carece de nombres, cabeceras y líneas originales.
    pub fn accept(
        self,
        review: RangeReview,
        boundaries: bool,
        participants: bool,
        warnings: bool,
    ) -> Result<Vec<FrozenLine>, ImportError> {
        let stale = review.session != self.id || review.revision != self.revision;
        if stale || !boundaries || !participants || !warnings {
            let reason = if stale {
                "stale_review"
            } else {
                "missing_confirmation"
            };
            tracing::warn!(
                target: LOG_TARGET,
                event_name = "import.accept_rejected",
                error_code = ImportError::Review.code(),
                reason,
                "Revisión no aceptada"
            );
            return Err(ImportError::Review);
        }
        tracing::info!(
            target: LOG_TARGET,
            event_name = "import.accepted",
            rows = review.rows.len(),
            "Tramo aceptado"
        );
        Ok(review.rows)
    }
}

/// Sustituye cada etiqueta por un alias en orden de aparición. Falla si el
/// tramo cruza una barrera o reúne demasiados participantes.
fn freeze(records: &[Record]) -> Result<Frozen, ImportError> {
    let mut aliases = BTreeMap::new();
    let mut rows = Vec::new();
    let mut warnings = Vec::new();
    for record in records {
        if record.is_barrier() {
            return Err(ImportError::Barrier);
        }
        let label = record.label.as_deref().ok_or(ImportError::Barrier)?;
        let next = aliases.len();
        let alias = *aliases
            .entry((record.identity.as_deref(), label))
            .or_insert(next);
        rows.push(FrozenLine {
            alias: alias_letter(alias)?,
            text: record.text.clone(),
        });
        for warning in &record.warnings {
            if !warnings.contains(warning) {
                warnings.push(*warning);
            }
        }
    }
    let labels: Vec<&str> = aliases.keys().map(|(_, label)| *label).collect();
    if has_similar_labels(&labels) {
        warnings.push(Warning::SimilarLabels);
    }
    Ok(Frozen {
        participants: aliases.len(),
        rows,
        warnings,
    })
}

/// Letra del participante número `index`, empezando por la A.
fn alias_letter(index: usize) -> Result<String, ImportError> {
    u8::try_from(index)
        .ok()
        .filter(|index| usize::from(*index) < PARTICIPANT_LIMIT)
        .map(|index| char::from(FIRST_ALIAS + index).to_string())
        .ok_or(ImportError::Participants)
}

/// `true` si dos etiquetas distintas se leen igual: mismas letras sin contar
/// mayúsculas, espacios en los extremos ni forma de composición.
fn has_similar_labels(labels: &[&str]) -> bool {
    labels.iter().enumerate().any(|(index, label)| {
        labels[index + 1..].iter().any(|other| {
            label
                .trim()
                .to_lowercase()
                .nfc()
                .eq(other.trim().to_lowercase().nfc())
        })
    })
}
