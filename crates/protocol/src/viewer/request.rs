//! Peticiones de contexto del visor: una por posición privada, que se puede
//! cancelar y volver a activar.
use super::{Comparison, LOG_TARGET, ViewerCase};
use crate::{Document, Error, Operation, limits::REQUEST_FORMAT_VERSION, read_document};

/// Petición de contexto emitida por este expediente.
#[derive(Clone)]
pub(super) struct ContextRequest {
    pub(super) id: String,
    /// Sobre de la petición, tal como se exporta.
    pub(super) envelope: Vec<u8>,
    /// `false` cuando el usuario la canceló: una ampliación ya no la satisface.
    pub(super) active: bool,
}

/// Estado de una petición de contexto, tal como lo ve quien la hizo.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RequestState {
    /// La posición pedida ya está a la vista.
    Satisfied,
    /// Activa: una ampliación puede satisfacerla.
    Pending,
    /// Cancelada por la persona: una ampliación ya no la satisface.
    Cancelled,
}

impl ViewerCase {
    /// Sin discrepancia en el cotejo, el expediente admite peticiones y
    /// ampliaciones. Es la misma comprobación que hace cada operación.
    pub fn can_exchange(&self) -> bool {
        self.comparison != Comparison::Mismatch
    }
    fn exchange_open(&self) -> Result<(), Error> {
        if self.can_exchange() {
            Ok(())
        } else {
            Err(Error::CompareMismatch)
        }
    }
    fn state_of(&self, position: u16, request: &ContextRequest) -> RequestState {
        if self.lines.contains_key(&position) {
            RequestState::Satisfied
        } else if request.active {
            RequestState::Pending
        } else {
            RequestState::Cancelled
        }
    }
    /// Posición y estado de cada petición hecha con este expediente.
    pub fn request_states(&self) -> Vec<(u16, RequestState)> {
        self.requests
            .iter()
            .map(|(position, request)| (*position, self.state_of(*position, request)))
            .collect()
    }
    /// La posición existe en el recibo y sigue privada: `Profile` si queda
    /// fuera del tramo y `AlreadyExposed` si ya está a la vista.
    pub fn check_position(&self, position: u16) -> Result<(), Error> {
        if position == 0 || position > self.n {
            return Err(Error::Profile);
        }
        if self.lines.contains_key(&position) {
            return Err(Error::AlreadyExposed);
        }
        Ok(())
    }
    /// Lo que [`Self::make_request`] comprueba antes de crear o repetir una
    /// petición, sin cambiar nada.
    pub fn check_request(&self, position: u16) -> Result<(), Error> {
        self.exchange_open()?;
        self.check_position(position)?;
        match self.requests.get(&position) {
            Some(request) if !request.active => Err(Error::RequestMismatch),
            _ => Ok(()),
        }
    }
    /// Lo que [`Self::cancel_request`] comprueba: solo se cancela una
    /// petición pendiente.
    pub fn check_cancel(&self, position: u16) -> Result<(), Error> {
        match self.requests.get(&position) {
            Some(request) if self.state_of(position, request) == RequestState::Pending => Ok(()),
            _ => Err(Error::RequestMismatch),
        }
    }
    /// Lo que [`Self::reactivate_request`] comprueba: solo se reactiva una
    /// petición cancelada, y no mientras el cotejo discrepe.
    pub fn check_reactivate(&self, position: u16) -> Result<(), Error> {
        self.exchange_open()?;
        if self.lines.contains_key(&position) {
            return Err(Error::AlreadyExposed);
        }
        match self.requests.get(&position) {
            Some(request) if !request.active => Ok(()),
            _ => Err(Error::RequestMismatch),
        }
    }

    /// Prepara la petición de una posición privada y la deja activa; repetirla
    /// devuelve la misma petición.
    pub fn make_request(&mut self, position: u16) -> Result<Vec<u8>, Error> {
        self.check_request(position)?;
        if let Some(request) = self.requests.get(&position) {
            return Ok(reuse_request(request));
        }
        let id = uuid::Uuid::new_v4().to_string();
        let envelope = serde_json::to_vec(&serde_json::json!({
            "v": REQUEST_FORMAT_VERSION,
            "kind": Operation::Request.as_str(),
            "receiptId": self.receipt_id,
            "requestId": id,
            "slot": position,
        }))
        .map_err(|_| Error::Format)?;
        read_document(Document::Envelope, &envelope)?;
        self.pending.insert(id.clone(), position);
        self.requests.insert(
            position,
            ContextRequest {
                id,
                envelope: envelope.clone(),
                active: true,
            },
        );
        self.revision += 1;
        tracing::debug!(
            target: LOG_TARGET,
            event_name = "request.prepared",
            result = "created",
            bytes = envelope.len(),
            "Petición de contexto creada"
        );
        Ok(envelope)
    }

    /// Bytes de la petición activa de una posición, para volver a exportarla
    /// tal cual.
    pub fn request_bytes(&self, position: u16) -> Result<&[u8], Error> {
        self.exchange_open()?;
        if self.lines.contains_key(&position) {
            return Err(Error::AlreadyExposed);
        }
        self.requests
            .get(&position)
            .filter(|request| request.active)
            .map(|request| request.envelope.as_slice())
            .ok_or(Error::RequestMismatch)
    }

    /// Cancela la petición de una posición: una ampliación ya no la satisface.
    pub fn cancel_request(&mut self, position: u16) -> Result<(), Error> {
        self.check_cancel(position)?;
        let request = self
            .requests
            .get_mut(&position)
            .ok_or(Error::RequestMismatch)?;
        request.active = false;
        self.pending.remove(&request.id);
        self.revision += 1;
        Ok(())
    }

    /// Vuelve a dejar activa una petición cancelada.
    pub fn reactivate_request(&mut self, position: u16) -> Result<(), Error> {
        self.check_reactivate(position)?;
        let request = self
            .requests
            .get_mut(&position)
            .ok_or(Error::RequestMismatch)?;
        request.active = true;
        self.pending.insert(request.id.clone(), position);
        self.revision += 1;
        Ok(())
    }
}

/// Una posición ya pedida devuelve la misma petición. Que no esté cancelada
/// lo ha comprobado antes [`ViewerCase::check_request`].
fn reuse_request(request: &ContextRequest) -> Vec<u8> {
    tracing::debug!(
        target: LOG_TARGET,
        event_name = "request.prepared",
        result = "reused",
        bytes = request.envelope.len(),
        "Petición de contexto ya existente reutilizada"
    );
    request.envelope.clone()
}
