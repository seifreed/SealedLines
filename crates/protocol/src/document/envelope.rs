//! Sobre: lo que viaja en un archivo `.slines` o en una serie de códigos. Es
//! el único lector de sus campos: los demás módulos y capas reciben tipos.
use super::{
    Document, Rejection, compact::read_compact, decode_exact, nested, over, read_document,
};
use crate::{
    Error, Operation, format,
    limits::{COORDINATE_BYTES, DIGEST_BYTES, REQUEST_LIMIT},
};
use serde_json::Value;

/// Campos del sobre y de la entrega firmada que viaja dentro.
const KIND: &str = "kind";
use format::VERSION;
const KEY: &str = "key";
/// Coordenadas de la clave pública P-256 en formato JWK.
pub(crate) const KEY_X: &str = "x";
pub(crate) const KEY_Y: &str = "y";
const DELIVERY: &str = "delivery";
const RECEIPT_ID: &str = "receiptId";
const REQUEST_ID: &str = "requestId";
const SLOT: &str = "slot";
const SLOTS: &str = "slots";
const PRESENTATION: &str = "presentation";

/// Una petición tiene un límite propio, menor que el del sobre.
pub(super) fn check_request_size(value: &Value, size: usize) -> Result<(), Rejection> {
    if kind_of(value) == Some(Operation::Request) && size > REQUEST_LIMIT {
        return Err(over(REQUEST_LIMIT));
    }
    Ok(())
}

/// Operación que declara un sobre o una entrega; `None` si no es ninguna.
pub(super) fn kind_of(value: &Value) -> Option<Operation> {
    value
        .get(KIND)
        .and_then(Value::as_str)
        .and_then(Operation::parse)
}

pub(super) fn validate(value: &Value) -> Result<(), Rejection> {
    if let Some(key) = value.get(KEY) {
        for coordinate in [KEY_X, KEY_Y] {
            let encoded = key.get(coordinate).and_then(Value::as_str);
            decode_exact(encoded.ok_or(Error::Format)?, COORDINATE_BYTES)?;
        }
    }
    if let Some(delivery) = value.get(DELIVERY) {
        read_compact(delivery.as_str().ok_or(Error::Format)?).map_err(nested)?;
    }
    if let Some(id) = value.get(RECEIPT_ID) {
        decode_exact(id.as_str().ok_or(Error::Format)?, DIGEST_BYTES)?;
    }
    Ok(())
}

/// Lo que un sobre declara de sí mismo: de qué recibo es, a qué petición
/// corresponde y qué posiciones pide o revela. Sale del propio documento, sin
/// comprobar ninguna firma: sirve para buscar el expediente, no para creerlo.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Declared {
    /// Identificador del recibo.
    pub receipt_id: String,
    /// Identificador de la petición; una entrega inicial no tiene.
    pub request_id: Option<String>,
    /// Posiciones que una entrega revela, o la que una petición pide.
    pub positions: Vec<u16>,
}

/// Lo que pide una petición de contexto: una posición de un recibo, con el
/// identificador que la ampliación debe repetir. El esquema exige los tres
/// campos, así que una petición leída los trae siempre.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Requested {
    /// Identificador del recibo.
    pub receipt_id: String,
    /// Identificador de la petición.
    pub request_id: String,
    /// Posición pedida.
    pub position: u16,
}

/// Sobre de intercambio con estructura válida. No acredita ninguna firma.
pub struct Envelope {
    kind: Operation,
    value: Value,
}

impl Envelope {
    /// Lee un sobre: tamaño, JSON estricto, esquema y reglas propias.
    pub fn read(bytes: &[u8]) -> Result<Self, Error> {
        let value = read_document(Document::Envelope, bytes)?;
        // El esquema solo admite las tres operaciones.
        let kind = kind_of(&value).ok_or(Error::Format)?;
        Ok(Self { kind, value })
    }
    /// Operación del sobre: entrega inicial, petición o ampliación.
    pub fn kind(&self) -> Operation {
        self.kind
    }
    /// Posición que pide una petición; `None` si el sobre es una entrega.
    pub fn slot(&self) -> Option<u16> {
        self.value.get(SLOT).and_then(format::position)
    }
    /// Lo que pide el sobre de una petición; `None` si el sobre es una
    /// entrega. Sale del propio documento: sirve para buscar el expediente y
    /// la posición, no para creer nada.
    pub fn request(&self) -> Option<Requested> {
        if self.kind != Operation::Request {
            return None;
        }
        let text = |name: &str| self.value.get(name).and_then(Value::as_str);
        Some(Requested {
            receipt_id: text(RECEIPT_ID)?.to_owned(),
            request_id: text(REQUEST_ID)?.to_owned(),
            position: self.slot()?,
        })
    }
    /// Lo que el sobre declara. El de una petición lo lleva escrito; el de
    /// una entrega está en su contenido firmado, que aquí se lee sin
    /// comprobar la firma.
    pub fn declared(&self) -> Result<Declared, Error> {
        if self.kind == Operation::Request {
            return declared_in(&self.value, self.slot().map(|slot| vec![slot]));
        }
        let payload = self.delivery_payload()?;
        declared_in(&payload, DeliveryClaims(&payload).slots())
    }
    /// JWS compacto de la entrega firmada que viaja en el sobre.
    pub(crate) fn delivery(&self) -> Option<&str> {
        self.value.get(DELIVERY).and_then(Value::as_str)
    }
    /// Clave pública que acompaña a una entrega inicial; las demás no llevan.
    pub(crate) fn key(&self) -> Option<&Value> {
        self.value.get(KEY)
    }
    /// Versión de formato que declara el sobre.
    pub(crate) fn version(&self) -> Option<&Value> {
        self.value.get(VERSION)
    }
    /// El sobre tal como se leyó, para serializarlo de nuevo.
    pub(crate) fn value(&self) -> &Value {
        &self.value
    }
    /// Contenido de la entrega firmada, con estructura válida y sin firma
    /// comprobada.
    pub(crate) fn delivery_payload(&self) -> Result<Value, Error> {
        let (_, payload) = read_compact(self.delivery().ok_or(Error::Format)?)?;
        read_document(Document::Delivery, &payload)
    }
}

/// Recibo, petición y posiciones de un documento que los lleva escritos.
fn declared_in(value: &Value, positions: Option<Vec<u16>>) -> Result<Declared, Error> {
    Ok(Declared {
        receipt_id: value
            .get(RECEIPT_ID)
            .and_then(Value::as_str)
            .ok_or(Error::Format)?
            .to_owned(),
        request_id: value
            .get(REQUEST_ID)
            .and_then(Value::as_str)
            .map(str::to_owned),
        positions: positions.ok_or(Error::Format)?,
    })
}

/// Contenido firmado de una entrega, ya con estructura válida: los campos
/// que comprueba el verificador.
pub(crate) struct DeliveryClaims<'a>(pub(crate) &'a Value);

impl DeliveryClaims<'_> {
    /// Operación que declara la entrega.
    pub(crate) fn kind(&self) -> Option<Operation> {
        kind_of(self.0)
    }
    /// Versión de formato que declara la entrega.
    pub(crate) fn version(&self) -> Option<&Value> {
        self.0.get(VERSION)
    }
    /// Identificador del recibo que declara la entrega.
    pub(crate) fn receipt_id(&self) -> Option<&str> {
        self.0.get(RECEIPT_ID).and_then(Value::as_str)
    }
    /// Petición a la que responde una ampliación.
    pub(crate) fn request_id(&self) -> Option<&str> {
        self.0.get(REQUEST_ID).and_then(Value::as_str)
    }
    /// Posiciones que la entrega dice revelar.
    pub(crate) fn slots(&self) -> Option<Vec<u16>> {
        self.0.get(SLOTS).and_then(format::positions)
    }
    /// Presentación SD-JWT: recibo y revelaciones.
    pub(crate) fn presentation(&self) -> Option<&str> {
        self.0.get(PRESENTATION).and_then(Value::as_str)
    }
}

/// Sobre de una petición de la posición `slot` de un recibo.
pub(crate) fn request_envelope(
    version: u8,
    receipt_id: &str,
    request_id: &str,
    slot: u16,
) -> Value {
    serde_json::json!({
        VERSION: version,
        KIND: Operation::Request.as_str(),
        RECEIPT_ID: receipt_id,
        REQUEST_ID: request_id,
        SLOT: slot,
    })
}

/// Contenido de una entrega, antes de firmarlo.
pub(crate) fn delivery_claims(
    version: u8,
    kind: Operation,
    receipt_id: &str,
    slots: &[u16],
    presentation: &str,
) -> Value {
    serde_json::json!({
        VERSION: version,
        KIND: kind.as_str(),
        RECEIPT_ID: receipt_id,
        SLOTS: slots,
        PRESENTATION: presentation,
    })
}

/// Añade a una entrega la petición a la que responde.
pub(crate) fn answer_request(claims: &mut Value, request_id: &str) {
    if let Some(fields) = claims.as_object_mut() {
        fields.insert(REQUEST_ID.into(), request_id.into());
    }
}

/// Copia de un sobre con otra entrega firmada en su interior.
pub(super) fn replace_delivery(envelope: &Value, delivery: String) -> Value {
    let mut copy = envelope.clone();
    if let Some(fields) = copy.as_object_mut() {
        fields.insert(DELIVERY.into(), delivery.into());
    }
    copy
}

/// Sustituye la presentación de una entrega.
pub(super) fn replace_presentation(claims: &mut Value, presentation: String) {
    if let Some(fields) = claims.as_object_mut() {
        fields.insert(PRESENTATION.into(), presentation.into());
    }
}

/// Sobre de una entrega ya firmada; solo la inicial lleva la clave pública.
pub(crate) fn delivery_envelope(
    version: u8,
    kind: Operation,
    delivery: &str,
    key: Option<&Value>,
) -> Value {
    match key {
        Some(key) => serde_json::json!({
            VERSION: version,
            KIND: kind.as_str(),
            DELIVERY: delivery,
            KEY: key,
        }),
        None => serde_json::json!({VERSION: version, KIND: kind.as_str(), DELIVERY: delivery}),
    }
}
