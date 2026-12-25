//! Emisor: firma el recibo de un tramo y entrega solo lo que su dueño autoriza.
mod consent;
mod delivery;
mod issue;
/// Emisión v1, solo con la característica `testing`.
#[cfg(feature = "testing")]
pub(crate) mod legacy;
/// Datos que solo miran las pruebas, con la característica `testing`.
#[cfg(feature = "testing")]
mod probe;
mod snapshot;
#[cfg(test)]
mod tests;

pub use consent::{Decision, Issued, SourcePreview};

use crate::{
    Envelope, Error, FrozenLine, VerifiedDelivery, ViewerCase, VisibleLine,
    document::{KEY_X, KEY_Y},
    format::TYPE_HEADER,
    limits::LABEL_LIMIT,
    viewer::{DeliveryKind, Origin, verify},
};
use affinidi_sd_jwt::{JwtSigner, SdJwt, SdJwtError};
use base64::{Engine, prelude::BASE64_URL_SAFE_NO_PAD};
use jsonwebtoken::{Algorithm, EncodingKey, Header};
use p256::{SecretKey, elliptic_curve::point::AffineCoordinates};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

/// Componente de todos los eventos del emisor, sea cual sea el archivo que
/// los emite: el registro lo deriva del último tramo de este nombre.
pub(crate) const LOG_TARGET: &str = module_path!();
/// Firmante ES256 con la clave privada del expediente.
struct Signer {
    key: EncodingKey,
}
impl JwtSigner for Signer {
    fn algorithm(&self) -> &str {
        "ES256"
    }
    fn sign_jwt(&self, header: &Value, payload: &Value) -> Result<String, SdJwtError> {
        let mut h = Header::new(Algorithm::ES256);
        h.typ = header
            .get(TYPE_HEADER)
            .and_then(Value::as_str)
            .map(str::to_owned);
        jsonwebtoken::encode(&h, payload, &self.key)
            // El fallo de la biblioteca puede llevar texto ajeno: solo sale el
            // código estable del error que recibirá quien llama.
            .map_err(|_| SdJwtError::Signing(Error::Internal.code().into()))
    }
}

/// Expediente de emisión: el tramo, su recibo firmado y lo ya autorizado.
/// Contiene la clave privada; solo sale de la memoria cifrado por el almacén.
pub struct SourceCase {
    label: String,
    lines: Vec<FrozenLine>,
    signer: Signer,
    key: Value,
    full: SdJwt,
    receipt_id: String,
    exposed: BTreeSet<u16>,
    denied: BTreeSet<u16>,
    request_history: BTreeMap<String, u16>,
    initial: Option<Vec<u8>>,
    grants: BTreeMap<String, Vec<u8>>,
    revision: u64,
    /// Versión de formato del recibo: 1 o 2.
    version: u8,
    /// Posiciones de relleno que preceden al tramo real. Siempre 0 en la v1.
    offset: u16,
    /// Posiciones del recibo. En la v1 coincide con el número de mensajes.
    total: u16,
}

impl SourceCase {
    /// Mensajes del tramo tal como se importaron, también los no revelados.
    /// Nunca salen del equipo de la fuente.
    pub fn private_lines(&self) -> &[FrozenLine] {
        &self.lines
    }
    /// Posición del recibo que ocupa el mensaje número `ordinal` del tramo,
    /// contando desde 1. En la v1 es el propio número; en la v2 depende del
    /// desplazamiento. Un número que no es de ningún mensaje da una posición
    /// que la selección rechaza.
    pub fn position_of(&self, ordinal: u16) -> u16 {
        self.offset.saturating_add(ordinal)
    }
    /// El tramo tal como lo tiene su dueño: todos los mensajes, cada uno con
    /// la posición del recibo que ocupa. Nunca sale del equipo de la fuente.
    pub fn own_lines(&self) -> Vec<VisibleLine> {
        self.span_showing(|_| true)
    }
    /// El tramo con solo `shown` a la vista: los demás mensajes quedan como
    /// hueco. No incluye el relleno, que no es ningún mensaje.
    pub fn span_with(&self, shown: &[u16]) -> Vec<VisibleLine> {
        self.span_showing(|position| shown.contains(&position))
    }
    /// El recibo tal como lo tiene quien lo recibió: todas sus posiciones,
    /// también el relleno de la v2, con lo autorizado a la vista.
    pub fn recipient_lines(&self) -> Vec<VisibleLine> {
        self.receipt_showing(|position| self.exposed.contains(&position))
    }
    /// El recibo como lo tendría quien lo recibe si solo `shown` estuviera a
    /// la vista: todas sus posiciones, también el relleno de la v2.
    pub fn receipt_with(&self, shown: &[u16]) -> Vec<VisibleLine> {
        self.receipt_showing(|position| shown.contains(&position))
    }
    /// Los mensajes del tramo, a la vista o como hueco según `shown`.
    fn span_showing(&self, shown: impl Fn(u16) -> bool) -> Vec<VisibleLine> {
        self.real_positions()
            .into_iter()
            .map(|position| self.seen(position, &shown))
            .collect()
    }
    /// Todas las posiciones del recibo, a la vista o como hueco según `shown`.
    fn receipt_showing(&self, shown: impl Fn(u16) -> bool) -> Vec<VisibleLine> {
        (1..=self.total)
            .map(|position| self.seen(position, &shown))
            .collect()
    }
    /// Una posición del recibo: su mensaje si existe y `shown` lo enseña.
    fn seen(&self, position: u16, shown: &impl Fn(u16) -> bool) -> VisibleLine {
        match self.line(position) {
            Some(line) if shown(position) => VisibleLine::Revealed {
                position,
                alias: line.alias.clone(),
                text: line.text.clone(),
            },
            _ => VisibleLine::Private { position },
        }
    }
    /// Identificador del recibo de este expediente.
    pub fn receipt_id(&self) -> &str {
        &self.receipt_id
    }
    /// Etiqueta local del destinatario. No sale del equipo de la fuente.
    pub fn recipient_label(&self) -> &str {
        &self.label
    }
    /// Posiciones del recibo que la fuente ya ha autorizado revelar.
    pub fn authorized(&self) -> Vec<u16> {
        self.exposed.iter().copied().collect()
    }
    /// Número de cambios guardables del expediente; crece con cada decisión.
    pub fn revision(&self) -> u64 {
        self.revision
    }
    /// Comprueba de nuevo, con la clave de este expediente, una entrega que
    /// este mismo equipo reservó. Un fallo es de integridad del estado
    /// propio, no un rechazo de un archivo ajeno: quien la pide deja el
    /// único evento. Una petición no es una entrega que la fuente reserve.
    pub fn verify_reserved(&self, envelope: &Envelope) -> Result<VerifiedDelivery, Error> {
        let kind = DeliveryKind::of(envelope.kind()).ok_or(Error::Format)?;
        verify(envelope, kind, &self.key, Origin::Stored)
    }
    /// Posiciones del recibo que ocupan los mensajes reales, en orden.
    fn real_positions(&self) -> Vec<u16> {
        (self.offset + 1..=self.total)
            .take(self.lines.len())
            .collect()
    }
    /// Mensaje de una posición del recibo; `None` si es relleno o no existe.
    fn line(&self, position: u16) -> Option<&FrozenLine> {
        line_at(&self.lines, self.offset, position)
    }
    /// La emisión completa, vista por un visor, coincide con el tramo y deja
    /// privadas todas las posiciones de relleno.
    fn matches_viewer(&self, viewer: &ViewerCase) -> bool {
        let visible = viewer.visible_lines();
        visible.len() == usize::from(self.total)
            && visible.iter().all(|line| match line {
                VisibleLine::Revealed {
                    position,
                    alias,
                    text,
                } => self
                    .line(*position)
                    .is_some_and(|l| l.alias == *alias && l.text == *text),
                VisibleLine::Private { position } => self.line(*position).is_none(),
            })
    }
}

/// Mensaje que ocupa `position` en un recibo cuyo tramo empieza tras `offset`
/// posiciones de relleno.
fn line_at(lines: &[FrozenLine], offset: u16, position: u16) -> Option<&FrozenLine> {
    position
        .checked_sub(offset + 1)
        .and_then(|index| lines.get(usize::from(index)))
}

/// El rótulo del destinatario es visible, breve y sin caracteres de control.
fn label_is_valid(label: &str) -> bool {
    !label.trim().is_empty()
        && label.chars().count() <= LABEL_LIMIT
        && !label.chars().any(char::is_control)
}

/// Clave pública en formato JWK. La de una clave privada es siempre un punto
/// de la curva con sus dos coordenadas.
fn public_jwk(secret: &SecretKey) -> Value {
    let public = secret.public_key();
    let point = public.as_affine();
    let x = BASE64_URL_SAFE_NO_PAD.encode(point.x());
    let y = BASE64_URL_SAFE_NO_PAD.encode(point.y());
    json!({"kty": "EC", "crv": "P-256", KEY_X: x, KEY_Y: y})
}
