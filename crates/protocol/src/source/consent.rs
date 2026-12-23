//! Consentimiento: vista previa de lo que verá el destinatario y decisión.
use super::{LOG_TARGET, SourceCase};
use crate::{Declared, Envelope, Error, Operation, VisibleLine, limits::PREVIEW_LIFETIME};
use std::{collections::BTreeSet, time::Instant};

/// Lo que la fuente decide ante una vista de consentimiento.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decision {
    /// Firmar y entregar lo que la vista enseñaba.
    Approve {
        /// La persona confirmó que todo el tramo quedará visible. Solo se
        /// exige cuando la vista lo anuncia.
        confirm_all: bool,
    },
    /// Negarse: queda una anotación local y no se produce ningún archivo.
    Deny,
}

/// Entrega recién firmada.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Issued {
    /// Bytes exactos del sobre que recibirá el destinatario.
    pub bytes: Vec<u8>,
    /// Petición a la que responde; una entrega inicial no responde a ninguna.
    pub request_id: Option<String>,
}

/// La selección no es una lista creciente de mensajes del tramo.
struct InvalidSelection;

/// Consentimiento efímero ligado al expediente y a su revisión.
pub struct SourcePreview {
    pub(super) receipt_id: String,
    pub(super) revision: u64,
    pub(super) expires: Instant,
    pub(super) slots: Vec<u16>,
    pub(super) request_id: Option<String>,
    pub(super) output: Vec<VisibleLine>,
    pub(super) cumulative: Vec<u16>,
    pub(super) all_visible: bool,
    pub(super) previously_denied: bool,
}
impl SourcePreview {
    /// Líneas tal como las vería el destinatario si se aprueba.
    pub fn output(&self) -> &[VisibleLine] {
        &self.output
    }
    /// Posiciones que quedarían reveladas en total, contando las ya entregadas.
    pub fn cumulative(&self) -> &[u16] {
        &self.cumulative
    }
    /// Si aprobar dejaría a la vista todos los mensajes del tramo.
    pub fn all_visible(&self) -> bool {
        self.all_visible
    }
    /// Si la fuente ya denegó antes esta misma petición.
    pub fn previously_denied(&self) -> bool {
        self.previously_denied
    }
}

impl SourceCase {
    /// Vista previa de la primera entrega; caduca a partir de `now`.
    pub fn preview_initial(&self, slots: &[u16], now: Instant) -> Result<SourcePreview, Error> {
        if self.initial.is_some() {
            return Err(selection_rejected("already_issued", Error::AlreadyExposed));
        }
        self.preview(slots, None, now)
            .map_err(|InvalidSelection| selection_rejected("slots", Error::Profile))
    }
    /// Vista previa de la ampliación que pide `bytes`; caduca a partir de `now`.
    pub fn preview_request(&self, bytes: &[u8], now: Instant) -> Result<SourcePreview, Error> {
        if self.initial.is_none() {
            return Err(request_rejected("no_initial", Error::UnknownReceipt));
        }
        let envelope = Envelope::read(bytes).map_err(|e| request_rejected("document", e))?;
        if envelope.kind() != Operation::Request {
            return Err(request_rejected("kind", Error::Format));
        }
        let request = envelope
            .declared()
            .map_err(|e| request_rejected("slot", e))?;
        let position = self.requested_position(&request)?;
        let request_id = request
            .request_id
            .ok_or_else(|| request_rejected("request_id", Error::Format))?;
        if self.grants.contains_key(&request_id)
            || self
                .request_history
                .get(&request_id)
                .is_some_and(|p| *p != position)
        {
            return Err(request_rejected("history", Error::RequestMismatch));
        }
        self.preview(&[position], Some(request_id), now)
            .map_err(|InvalidSelection| request_rejected("slot", Error::Profile))
    }
    /// Posición que pide una petición de este recibo y que aún puede concederse.
    fn requested_position(&self, request: &Declared) -> Result<u16, Error> {
        if request.receipt_id != self.receipt_id {
            return Err(request_rejected("receipt", Error::ReceiptConflict));
        }
        let position = *request
            .positions
            .first()
            .ok_or_else(|| request_rejected("slot", Error::Format))?;
        // Relleno de la v2: no hay mensaje que mostrar ni que conceder. No deja
        // rastro en el expediente ni produce ningún archivo.
        if position <= self.total && self.line(position).is_none() {
            return Err(request_rejected("filler", Error::Filler));
        }
        if self.exposed.contains(&position) {
            return Err(request_rejected("already_exposed", Error::AlreadyExposed));
        }
        Ok(position)
    }
    fn preview(
        &self,
        slots: &[u16],
        request_id: Option<String>,
        now: Instant,
    ) -> Result<SourcePreview, InvalidSelection> {
        if slots.is_empty()
            || !slots.is_sorted_by(|before, after| before < after)
            || slots.iter().any(|s| self.line(*s).is_none())
        {
            return Err(InvalidSelection);
        }
        let cumulative: BTreeSet<_> = self.exposed.iter().chain(slots).copied().collect();
        // Lo que verá el destinatario: todas las posiciones del recibo.
        let output = (1..=self.total)
            .map(|position| match self.line(position) {
                Some(line) if slots.contains(&position) => VisibleLine::Revealed {
                    position,
                    alias: line.alias.clone(),
                    text: line.text.clone(),
                },
                _ => VisibleLine::Private { position },
            })
            .collect();
        Ok(SourcePreview {
            receipt_id: self.receipt_id.clone(),
            revision: self.revision,
            expires: now + PREVIEW_LIFETIME,
            slots: slots.into(),
            request_id,
            output,
            all_visible: cumulative.len() == self.lines.len(),
            cumulative: cumulative.into_iter().collect(),
            previously_denied: slots.iter().any(|s| self.denied.contains(s)),
        })
    }
    /// Aplica la decisión de la fuente sobre una vista previa. Denegar
    /// registra únicamente una negativa local y devuelve `None`: cero
    /// archivos. Una vista previa caducada en `now` no se firma.
    pub fn decide(
        &mut self,
        preview: SourcePreview,
        decision: Decision,
        now: Instant,
    ) -> Result<Option<Issued>, Error> {
        if let Some(reason) = self.stale_reason(&preview, now) {
            tracing::warn!(
                target: LOG_TARGET,
                event_name = "consent.stale_preview",
                error_code = Error::StalePreview.code(),
                reason,
                "Vista previa caducada; no se firma nada"
            );
            return Err(Error::StalePreview);
        }
        let Decision::Approve { confirm_all } = decision else {
            self.deny(preview);
            return Ok(None);
        };
        if preview.all_visible && !confirm_all {
            tracing::warn!(
                target: LOG_TARGET,
                event_name = "consent.required",
                error_code = Error::ConsentRequired.code(),
                "Falta confirmar que todo el tramo quedará visible; no se firma nada"
            );
            return Err(Error::ConsentRequired);
        }
        self.approve(preview).map(Some)
    }
    /// Motivo por el que una vista previa ya no vale para este expediente.
    fn stale_reason(&self, preview: &SourcePreview, now: Instant) -> Option<&'static str> {
        if preview.receipt_id != self.receipt_id {
            Some("receipt")
        } else if preview.revision != self.revision {
            Some("revision")
        } else if now >= preview.expires {
            Some("expired")
        } else {
            None
        }
    }
    /// Anota la negativa a una petición. No firma ni produce archivos.
    fn deny(&mut self, preview: SourcePreview) {
        if let Some(id) = preview.request_id
            && let Some(slot) = preview.slots.first()
        {
            self.request_history.insert(id, *slot);
            self.denied.extend(preview.slots);
        }
        self.revision += 1;
    }
    /// Firma la entrega y anota lo que queda expuesto.
    fn approve(&mut self, preview: SourcePreview) -> Result<Issued, Error> {
        let bytes = self.delivery(&preview.slots, preview.request_id.as_deref())?;
        match &preview.request_id {
            Some(id) => {
                if let Some(slot) = preview.slots.first() {
                    self.request_history.insert(id.clone(), *slot);
                }
                self.grants.insert(id.clone(), bytes.clone());
            }
            None => self.initial = Some(bytes.clone()),
        }
        self.exposed.extend(preview.slots);
        self.revision += 1;
        Ok(Issued {
            bytes,
            request_id: preview.request_id,
        })
    }
}

/// Deja constancia de una selección inicial rechazada y devuelve su error.
fn selection_rejected(reason: &'static str, error: Error) -> Error {
    tracing::warn!(
        target: LOG_TARGET,
        event_name = "selection.rejected",
        error_code = error.code(),
        reason,
        "Selección inicial rechazada"
    );
    error
}

/// Deja constancia de una petición rechazada y devuelve su error.
fn request_rejected(reason: &'static str, error: Error) -> Error {
    tracing::warn!(
        target: LOG_TARGET,
        event_name = "request.rejected",
        error_code = error.code(),
        reason,
        "Petición de contexto rechazada"
    );
    error
}
