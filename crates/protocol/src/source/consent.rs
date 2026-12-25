//! Consentimiento: vista previa de lo que verá el destinatario y decisión.
use super::{LOG_TARGET, SourceCase};
use crate::{Envelope, Error, Requested, VisibleLine, limits::PREVIEW_LIFETIME};
use std::{collections::BTreeSet, time::Instant};

/// Lo que la fuente decide ante una vista de consentimiento: lo que la
/// persona eligió, que quien la atiende lleva a [`SourceCase::approve`] o a
/// [`SourceCase::deny`].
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

/// Lo que una vista previa propone entregar. Una ampliación responde a una
/// petición y lleva exactamente su posición: no hay vista de una petición sin
/// posición ni con varias.
enum Proposal {
    /// Primera entrega: las posiciones elegidas, en orden creciente.
    Initial { slots: Vec<u16> },
    /// Ampliación de la petición `id`, que pide la posición `slot`.
    Request { id: String, slot: u16 },
}
impl Proposal {
    /// Posiciones que la entrega revelaría.
    fn slots(&self) -> &[u16] {
        match self {
            Self::Initial { slots } => slots,
            Self::Request { slot, .. } => std::slice::from_ref(slot),
        }
    }
    /// Posición que pide la petición a la que responde; la primera entrega
    /// no responde a ninguna.
    fn requested(&self) -> Option<u16> {
        match self {
            Self::Initial { .. } => None,
            Self::Request { slot, .. } => Some(*slot),
        }
    }
    /// Petición a la que responde; la primera entrega, a ninguna.
    fn request_id(&self) -> Option<&str> {
        match self {
            Self::Initial { .. } => None,
            Self::Request { id, .. } => Some(id),
        }
    }
}

/// Consentimiento efímero ligado al expediente y a su revisión.
pub struct SourcePreview {
    receipt_id: String,
    revision: u64,
    expires: Instant,
    proposal: Proposal,
    output: Vec<VisibleLine>,
    cumulative: Vec<u16>,
    all_visible: bool,
    previously_denied: bool,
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
    /// Lo que la persona debe haber confirmado para aprobar esta vista: si
    /// anuncia que todo el tramo quedará visible, `confirm_all`. Es la regla
    /// que aplica [`SourceCase::approve`]; quien va a preguntar algo más a
    /// la persona antes de aprobar la comprueba primero.
    pub fn check_consent(&self, confirm_all: bool) -> Result<(), Error> {
        if self.all_visible && !confirm_all {
            tracing::warn!(
                target: LOG_TARGET,
                event_name = "consent.required",
                error_code = Error::ConsentRequired.code(),
                "Falta confirmar que todo el tramo quedará visible; no se firma nada"
            );
            return Err(Error::ConsentRequired);
        }
        Ok(())
    }
}

impl SourceCase {
    /// Vista previa de la primera entrega; caduca a partir de `now`.
    pub fn preview_initial(&self, slots: &[u16], now: Instant) -> Result<SourcePreview, Error> {
        if self.initial.is_some() {
            return Err(selection_rejected("already_issued", Error::AlreadyExposed));
        }
        self.preview(
            Proposal::Initial {
                slots: slots.into(),
            },
            now,
        )
        .map_err(|InvalidSelection| selection_rejected("slots", Error::Draft))
    }
    /// Vista previa de la ampliación que pide `bytes`; caduca a partir de `now`.
    pub fn preview_request(&self, bytes: &[u8], now: Instant) -> Result<SourcePreview, Error> {
        if self.initial.is_none() {
            return Err(request_rejected("no_initial", Error::UnknownReceipt));
        }
        let envelope = Envelope::read(bytes).map_err(|e| request_rejected("document", e))?;
        let Some(request) = envelope.request() else {
            return Err(request_rejected("kind", Error::Format));
        };
        let slot = self.requested_position(&request)?;
        let id = request.request_id;
        // Una petición ya concedida no llega aquí: su posición está a la
        // vista y la frena `requested_position`.
        if self.request_history.get(&id).is_some_and(|p| *p != slot) {
            return Err(request_rejected("history", Error::RequestMismatch));
        }
        self.preview(Proposal::Request { id, slot }, now)
            .map_err(|InvalidSelection| request_rejected("slot", Error::Profile))
    }
    /// Posición que pide una petición de este recibo y que aún puede concederse.
    fn requested_position(&self, request: &Requested) -> Result<u16, Error> {
        if request.receipt_id != self.receipt_id {
            return Err(request_rejected("receipt", Error::ReceiptConflict));
        }
        let position = request.position;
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
    fn preview(&self, proposal: Proposal, now: Instant) -> Result<SourcePreview, InvalidSelection> {
        let slots = proposal.slots();
        if slots.is_empty()
            || !slots.is_sorted_by(|before, after| before < after)
            || slots.iter().any(|s| self.line(*s).is_none())
        {
            return Err(InvalidSelection);
        }
        let cumulative: BTreeSet<_> = self.exposed.iter().chain(slots).copied().collect();
        // Lo que verá el destinatario: todas las posiciones del recibo.
        let output = self.receipt_showing(|position| slots.contains(&position));
        Ok(SourcePreview {
            receipt_id: self.receipt_id.clone(),
            revision: self.revision,
            expires: now + PREVIEW_LIFETIME,
            output,
            all_visible: cumulative.len() == self.lines.len(),
            cumulative: cumulative.into_iter().collect(),
            // Solo se niega una petición: la primera entrega no tiene
            // negativa anterior.
            previously_denied: proposal
                .requested()
                .is_some_and(|slot| self.denied.contains(&slot)),
            proposal,
        })
    }
    /// Firma lo que la vista previa enseñaba y anota lo que queda expuesto.
    /// Si la vista anunciaba que todo el tramo quedará visible, exige
    /// `confirm_all`. Una vista previa caducada en `now` no se firma.
    pub fn approve(
        &mut self,
        preview: SourcePreview,
        confirm_all: bool,
        now: Instant,
    ) -> Result<Issued, Error> {
        self.check_fresh(&preview, now)?;
        preview.check_consent(confirm_all)?;
        self.sign(preview)
    }
    /// Niega lo que la vista previa enseñaba: queda una anotación local y no
    /// se firma ni se produce ningún archivo. Una vista previa caducada en
    /// `now` tampoco se anota.
    pub fn deny(&mut self, preview: SourcePreview, now: Instant) -> Result<(), Error> {
        self.check_fresh(&preview, now)?;
        if let Proposal::Request { id, slot } = preview.proposal {
            self.request_history.insert(id, slot);
            self.denied.insert(slot);
        }
        self.revision += 1;
        Ok(())
    }
    /// La vista previa sigue siendo de este expediente, en su revisión, y no
    /// ha caducado en `now`.
    fn check_fresh(&self, preview: &SourcePreview, now: Instant) -> Result<(), Error> {
        let Some(reason) = self.stale_reason(preview, now) else {
            return Ok(());
        };
        tracing::warn!(
            target: LOG_TARGET,
            event_name = "consent.stale_preview",
            error_code = Error::StalePreview.code(),
            reason,
            "Vista previa caducada; no se firma nada"
        );
        Err(Error::StalePreview)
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
    /// Firma la entrega y anota lo que queda expuesto.
    fn sign(&mut self, preview: SourcePreview) -> Result<Issued, Error> {
        let proposal = preview.proposal;
        let bytes = self.delivery(proposal.slots(), proposal.request_id())?;
        self.exposed.extend(proposal.slots());
        self.revision += 1;
        let request_id = match proposal {
            Proposal::Initial { .. } => {
                self.initial = Some(bytes.clone());
                None
            }
            Proposal::Request { id, slot } => {
                self.request_history.insert(id.clone(), slot);
                self.grants.insert(id.clone(), bytes.clone());
                Some(id)
            }
        };
        Ok(Issued { bytes, request_id })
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
