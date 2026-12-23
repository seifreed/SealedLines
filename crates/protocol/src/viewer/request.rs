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

impl ViewerCase {
    /// Posición y estado visible de cada petición hecha con este expediente.
    pub fn request_states(&self) -> Vec<(u16, String)> {
        self.requests
            .iter()
            .map(|(position, request)| {
                let state = if self.lines.contains_key(position) {
                    "satisfecha"
                } else if request.active {
                    "pendiente"
                } else {
                    "cancelada"
                };
                (*position, state.into())
            })
            .collect()
    }

    /// Prepara la petición de una posición privada y la deja activa; repetirla
    /// devuelve la misma petición.
    pub fn make_request(&mut self, position: u16) -> Result<Vec<u8>, Error> {
        if self.comparison == Comparison::Mismatch {
            return Err(Error::CompareMismatch);
        }
        if position == 0 || position > self.n {
            return Err(Error::Profile);
        }
        if self.lines.contains_key(&position) {
            return Err(Error::AlreadyExposed);
        }
        if let Some(request) = self.requests.get(&position) {
            return reuse_request(request);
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
        if self.comparison == Comparison::Mismatch {
            return Err(Error::CompareMismatch);
        }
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
        if self.comparison == Comparison::Mismatch {
            return Err(Error::CompareMismatch);
        }
        if self.lines.contains_key(&position) {
            return Err(Error::AlreadyExposed);
        }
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

/// Una posición ya pedida devuelve la misma petición; si se canceló, no se
/// emite otra en su lugar.
fn reuse_request(request: &ContextRequest) -> Result<Vec<u8>, Error> {
    if !request.active {
        return Err(Error::RequestMismatch);
    }
    tracing::debug!(
        target: LOG_TARGET,
        event_name = "request.prepared",
        result = "reused",
        bytes = request.envelope.len(),
        "Petición de contexto ya existente reutilizada"
    );
    Ok(request.envelope.clone())
}
