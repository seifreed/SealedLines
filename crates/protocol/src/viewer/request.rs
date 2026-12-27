//! Peticiones de contexto del visor: una por posición privada, que se puede
//! cancelar y volver a activar.
use super::{Comparison, LOG_TARGET, ViewerCase};
use crate::{
    Entropy, Error, Requested, document::request_envelope, entropy, limits::REQUEST_FORMAT_VERSION,
};

/// Petición de contexto emitida por este expediente.
#[derive(Clone)]
pub(super) struct ContextRequest {
    /// Identificador de la petición.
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
    /// Falla si el cotejo discrepa.
    fn exchange_open(&self) -> Result<(), Error> {
        if self.can_exchange() {
            Ok(())
        } else {
            Err(Error::CompareMismatch)
        }
    }
    /// Estado de la petición de una posición.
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
    pub(crate) fn check_position(&self, position: u16) -> Result<(), Error> {
        if position == 0 || position > self.total {
            return Err(Error::Profile);
        }
        if self.lines.contains_key(&position) {
            return Err(Error::AlreadyExposed);
        }
        Ok(())
    }
    /// Lo que [`Self::make_request`] comprueba antes de crear o repetir una
    /// petición, sin cambiar nada: quien va a preguntar algo a la persona
    /// antes de crearla lo comprueba primero.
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
    pub(crate) fn check_cancel(&self, position: u16) -> Result<(), Error> {
        match self.requests.get(&position) {
            Some(request) if self.state_of(position, request) == RequestState::Pending => Ok(()),
            _ => Err(Error::RequestMismatch),
        }
    }
    /// Lo que [`Self::reactivate_request`] comprueba: solo se reactiva una
    /// petición cancelada, y no mientras el cotejo discrepe.
    pub(crate) fn check_reactivate(&self, position: u16) -> Result<(), Error> {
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
    /// devuelve la misma petición. De `entropy` sale el identificador de una
    /// petición nueva.
    pub fn make_request(
        &mut self,
        position: u16,
        entropy: &mut dyn Entropy,
    ) -> Result<Vec<u8>, Error> {
        self.check_request(position)?;
        if let Some(request) = self.requests.get(&position) {
            return Ok(reuse_request(request));
        }
        let id = entropy::identifier(entropy).map_err(|_| request_failed())?;
        let envelope = serde_json::to_vec(&request_envelope(
            REQUEST_FORMAT_VERSION,
            &self.receipt_id,
            &id,
            position,
        ))
        .map_err(|_| Error::Format)?;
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
    pub(crate) fn request_bytes(&self, position: u16) -> Result<&[u8], Error> {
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

    /// Bytes de la petición que lleva ese identificador, para volver a
    /// exportarla tal cual. Con las mismas comprobaciones que
    /// [`Self::request_bytes`]: una petición cancelada, ya satisfecha o de un
    /// expediente cuyo cotejo discrepa no se exporta otra vez.
    pub fn retry_request(&self, request_id: &str) -> Result<&[u8], Error> {
        let position = self
            .requests
            .iter()
            .find_map(|(position, request)| (request.id == request_id).then_some(*position))
            .ok_or(Error::RequestMismatch)?;
        self.request_bytes(position)
    }

    /// Identificador de la petición activa de una posición, con las mismas
    /// comprobaciones que [`Self::request_bytes`].
    pub fn request_id(&self, position: u16) -> Result<&str, Error> {
        self.request_bytes(position)?;
        self.requests
            .get(&position)
            .map(|request| request.id.as_str())
            .ok_or(Error::RequestMismatch)
    }

    /// Lo que pide la petición activa de una posición, tal como lo lleva su
    /// sobre, con las mismas comprobaciones que [`Self::request_bytes`]:
    /// para entregarlo a quien decide sin volver a leer el sobre.
    pub fn requested(&self, position: u16) -> Result<Requested, Error> {
        Ok(Requested {
            receipt_id: self.receipt_id.clone(),
            request_id: self.request_id(position)?.to_owned(),
            position,
        })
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

/// El sistema no entregó azar para el identificador de la petición: no se
/// ha creado ninguna.
fn request_failed() -> Error {
    tracing::error!(
        target: LOG_TARGET,
        event_name = "request.failed",
        step = "request_id",
        error_code = Error::Internal.code(),
        "No se pudo generar la petición"
    );
    Error::Internal
}
