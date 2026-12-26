//! Identidad de una salida reservada dentro de un expediente.
use super::ports::Mode;
use sealedlines_protocol::{Issued, Operation};

/// Identificador de una salida reservada. La entrega inicial lleva el nombre
/// de la propia operación; una petición y la ampliación que la responde
/// llevan el identificador de la petición.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct OperationId(String);

impl OperationId {
    /// El de la entrega inicial de un expediente.
    pub fn initial() -> Self {
        Self(Operation::Initial.as_str().to_owned())
    }
    /// El de una petición, o el de la ampliación que la responde.
    pub(crate) fn of_request(request_id: &str) -> Self {
        Self(request_id.to_owned())
    }
    /// El de una entrega recién firmada: el de la petición a la que responde
    /// o, si no responde a ninguna, el de la entrega inicial.
    pub(crate) fn of_issued(issued: &Issued) -> Self {
        issued
            .request_id
            .as_deref()
            .map_or_else(Self::initial, Self::of_request)
    }
    /// El que una salida ya reservada tiene escrito, tal como lo guarda el
    /// almacén o lo devuelve la interfaz.
    pub fn from_stored(text: String) -> Self {
        Self(text)
    }
    /// Texto con el que se guarda y se enseña.
    pub fn as_str(&self) -> &str {
        &self.0
    }
    /// Qué es la salida, por el modo del almacén que la reservó: el lector
    /// solo reserva peticiones; en la fuente, la entrega inicial lleva su
    /// propio nombre y todo lo demás es una ampliación.
    pub fn kind(&self, mode: Mode) -> Operation {
        match mode {
            Mode::Viewer => Operation::Request,
            Mode::Source if *self == Self::initial() => Operation::Initial,
            Mode::Source => Operation::Grant,
        }
    }
    /// Petición a la que responde una ampliación de la fuente; `None` para
    /// la entrega inicial.
    pub(crate) fn answered_request(&self) -> Option<&str> {
        (*self != Self::initial()).then_some(self.as_str())
    }
}

/// Salida que una operación dejará fuera del almacén, para reservarla en la
/// misma transacción que guarda el expediente. Si su identificador ya consta,
/// el almacén conserva la que tenía (ver `SourceStore::save_source`).
#[derive(Clone, Copy)]
pub struct Reservation<'a> {
    /// Identificador de la salida dentro del expediente.
    pub operation_id: &'a OperationId,
    /// Qué es: entrega inicial, petición o ampliación.
    pub kind: Operation,
    /// Bytes exactos que se escribirán fuera.
    pub bytes: &'a [u8],
}

/// Salida reservada de un expediente.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReservedOutput {
    /// Identificador de la salida dentro del expediente.
    pub operation_id: OperationId,
    /// Consta como escrita fuera del almacén.
    pub written: bool,
}
