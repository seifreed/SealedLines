//! Sobre: lo que viaja en un archivo `.slines` o en una serie de códigos. Es
//! el único lector de sus campos: los demás módulos y capas reciben tipos.
use super::{
    Delivery, Document, PublicKey, Rejection, compact::read_compact, decode_exact, key, nested,
    over, read_as, read_delivery,
};
use crate::{
    DeliveryKind, Error, Operation,
    format::{self, VERSION},
    limits::{DIGEST_BYTES, REQUEST_LIMIT},
};
use serde_json::Value;

/// Campos del sobre y de la entrega firmada que viaja dentro.
const KIND: &str = "kind";
const KEY: &str = "key";
const DELIVERY: &str = "delivery";
pub(super) const RECEIPT_ID: &str = "receiptId";
pub(super) const REQUEST_ID: &str = "requestId";
const SLOT: &str = "slot";
pub(super) const SLOTS: &str = "slots";
pub(super) const PRESENTATION: &str = "presentation";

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

/// Lo que lleva un sobre según su operación. El esquema exige a cada una sus
/// campos, así que un sobre leído los trae siempre: una entrega inicial, su
/// clave; una petición, ninguna entrega.
pub(super) enum Content {
    /// Entrega inicial y la clave pública que la acompaña.
    Initial { delivery: String, key: PublicKey },
    /// Ampliación.
    Grant { delivery: String },
    /// Petición.
    Request(Requested),
}

/// Lee de un sobre su versión y lo que lleva, con las reglas que el esquema
/// no expresa.
pub(super) fn read(value: &Value) -> Result<(u8, Content), Rejection> {
    let text = |name: &str| value.get(name).and_then(Value::as_str).ok_or(Error::Format);
    let delivery = || {
        let compact = text(DELIVERY)?;
        read_compact(compact).map_err(nested)?;
        Ok::<_, Rejection>(compact.to_owned())
    };
    let version = format::declared_version(value).ok_or(Error::Format)?;
    let content = match kind_of(value).ok_or(Error::Format)? {
        Operation::Initial => {
            let key = key::read(value.get(KEY).ok_or(Error::Format)?)?;
            Content::Initial {
                delivery: delivery()?,
                key,
            }
        }
        Operation::Grant => Content::Grant {
            delivery: delivery()?,
        },
        Operation::Request => {
            let receipt_id = text(RECEIPT_ID)?;
            decode_exact::<DIGEST_BYTES>(receipt_id)?;
            Content::Request(Requested {
                receipt_id: receipt_id.to_owned(),
                request_id: text(REQUEST_ID)?.to_owned(),
                position: value
                    .get(SLOT)
                    .and_then(format::position)
                    .ok_or(Error::Format)?,
            })
        }
    };
    Ok((version, content))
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
/// identificador que la ampliación debe repetir.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Requested {
    /// Identificador del recibo.
    pub receipt_id: String,
    /// Identificador de la petición.
    pub request_id: String,
    /// Posición pedida.
    pub position: u16,
}

/// Entrega firmada tal como viaja en su sobre, con lo que el sobre dice de
/// ella. No acredita ninguna firma.
#[derive(Clone, Copy)]
pub(crate) struct Signed<'a> {
    /// Clase de entrega del sobre.
    pub(crate) kind: DeliveryKind,
    /// Versión de formato que declara el sobre.
    pub(crate) version: u8,
    /// JWS compacto de la entrega.
    pub(crate) compact: &'a str,
}
impl Signed<'_> {
    /// Contenido de la entrega, con estructura válida y sin firma comprobada.
    pub(crate) fn payload(&self) -> Result<Delivery, Error> {
        let (_, payload) = read_compact(self.compact)?;
        read_delivery(&payload)
    }
}

/// Lo que lleva un sobre, visto por quien va a comprobarlo.
pub(crate) enum Sealed<'a> {
    /// Entrega inicial, con la clave pública que la acompaña.
    Initial(Signed<'a>, &'a PublicKey),
    /// Ampliación: se comprueba con la clave del expediente que la espera.
    Grant(Signed<'a>),
    /// Petición: no lleva ninguna entrega.
    Request(&'a Requested),
}

/// Lo que lleva un sobre, para quien decide qué hacer con él: una petición,
/// con lo que pide, o una entrega de una clase.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Carried<'a> {
    /// Petición de una posición.
    Request(&'a Requested),
    /// Entrega inicial o ampliación.
    Delivery(DeliveryKind),
}

/// Sobre de intercambio con estructura válida, junto a los bytes exactos de
/// los que se leyó: quien lo recibe ya leído no vuelve a leerlo, y lo que
/// se guarda es lo que llegó. No acredita ninguna firma.
pub struct Envelope {
    version: u8,
    content: Content,
    bytes: Vec<u8>,
}

impl Envelope {
    /// Lee un sobre: tamaño, JSON estricto, esquema y reglas propias.
    pub fn read(bytes: &[u8]) -> Result<Self, Error> {
        read_as(Document::Envelope, bytes, |value| {
            let (version, content) = read(&value)?;
            Ok(Self {
                version,
                content,
                bytes: bytes.to_vec(),
            })
        })
    }
    /// Operación del sobre: entrega inicial, petición o ampliación.
    pub fn kind(&self) -> Operation {
        match self.content {
            Content::Initial { .. } => Operation::Initial,
            Content::Grant { .. } => Operation::Grant,
            Content::Request(_) => Operation::Request,
        }
    }
    /// Los bytes exactos de los que se leyó el sobre.
    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }
    /// Posición que pide una petición; `None` si el sobre es una entrega.
    pub fn slot(&self) -> Option<u16> {
        self.request().map(|request| request.position)
    }
    /// Lo que pide el sobre de una petición; `None` si el sobre es una
    /// entrega. Sale del propio documento: sirve para buscar el expediente y
    /// la posición, no para creer nada.
    pub fn request(&self) -> Option<&Requested> {
        match self.carried() {
            Carried::Request(request) => Some(request),
            Carried::Delivery(_) => None,
        }
    }
    /// Lo que lleva el sobre: una petición o una entrega de una clase.
    pub fn carried(&self) -> Carried<'_> {
        match self.sealed() {
            Sealed::Request(request) => Carried::Request(request),
            Sealed::Initial(signed, _) | Sealed::Grant(signed) => Carried::Delivery(signed.kind),
        }
    }
    /// Lo que el sobre declara. El de una petición lo lleva escrito; el de
    /// una entrega está en su contenido firmado, que aquí se lee sin
    /// comprobar la firma.
    pub fn declared(&self) -> Result<Declared, Error> {
        match self.sealed() {
            Sealed::Request(request) => Ok(Declared {
                receipt_id: request.receipt_id.clone(),
                request_id: Some(request.request_id.clone()),
                positions: vec![request.position],
            }),
            Sealed::Initial(signed, _) | Sealed::Grant(signed) => {
                let delivery = signed.payload()?;
                Ok(Declared {
                    receipt_id: delivery.receipt_id,
                    request_id: delivery.request_id,
                    positions: delivery.slots,
                })
            }
        }
    }
    /// Lo que lleva el sobre, para comprobarlo.
    pub(crate) fn sealed(&self) -> Sealed<'_> {
        let signed = |kind, compact| Signed {
            kind,
            version: self.version,
            compact,
        };
        match &self.content {
            Content::Initial { delivery, key } => {
                Sealed::Initial(signed(DeliveryKind::Initial, delivery), key)
            }
            Content::Grant { delivery } => Sealed::Grant(signed(DeliveryKind::Grant, delivery)),
            Content::Request(request) => Sealed::Request(request),
        }
    }
    /// Entrega firmada del sobre; `None` si es una petición, que no lleva.
    pub(crate) fn signed(&self) -> Option<Signed<'_>> {
        match self.sealed() {
            Sealed::Initial(signed, _) | Sealed::Grant(signed) => Some(signed),
            Sealed::Request(_) => None,
        }
    }
    /// Clave pública que acompaña a una entrega inicial; las demás no llevan.
    pub(crate) fn key(&self) -> Option<&PublicKey> {
        match self.sealed() {
            Sealed::Initial(_, key) => Some(key),
            Sealed::Grant(_) | Sealed::Request(_) => None,
        }
    }
}

/// La presentación que lleva escrita el contenido de una entrega.
pub(super) fn presentation_of(claims: &Value) -> Option<&str> {
    claims.get(PRESENTATION).and_then(Value::as_str)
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
    key: Option<&PublicKey>,
) -> Value {
    match key {
        Some(key) => serde_json::json!({
            VERSION: version,
            KIND: kind.as_str(),
            DELIVERY: delivery,
            KEY: key.jwk(),
        }),
        None => serde_json::json!({VERSION: version, KIND: kind.as_str(), DELIVERY: delivery}),
    }
}
