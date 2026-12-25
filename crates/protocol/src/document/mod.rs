//! Lectura estructural de los documentos v1 y v2: tamaño, JSON estricto,
//! esquema y reglas propias de cada uno. No comprueba ninguna firma.
mod altered;
mod compact;
mod delivery;
mod disclosure;
mod envelope;
mod receipt;
mod schemas;
mod strict;
#[cfg(test)]
mod tests;

pub use altered::altered_copy;
pub(crate) use compact::read_compact;
pub use envelope::{Declared, Envelope, Requested};
pub(crate) use envelope::{
    DeliveryClaims, KEY_X, KEY_Y, answer_request, delivery_claims, delivery_envelope,
    request_envelope,
};

use crate::{
    Error,
    limits::{DELIVERY_LIMIT, DISCLOSURE_LIMIT, HEADER_LIMIT, RECEIPT_LIMIT},
};
use base64::{Engine, prelude::BASE64_URL_SAFE_NO_PAD};
use schemas::Schema;
use serde_json::Value;

/// Destino de los eventos de este módulo: el diagnóstico deriva de él el campo
/// `component`, que no depende del archivo que emite.
const LOG_TARGET: &str = module_path!();

/// Clase de documento del formato, cada una con su contrato y su límite.
#[derive(Clone, Copy)]
pub(crate) enum Document {
    /// Sobre de intercambio.
    Envelope,
    /// Cabecera JOSE.
    Header,
    /// Contenido firmado de una entrega.
    Delivery,
    /// Contenido firmado del recibo.
    Receipt,
    /// Revelación de una línea.
    Disclosure,
}

impl Document {
    /// Nombre fijo para diagnóstico: no depende del contenido.
    fn token(self) -> &'static str {
        match self {
            Self::Envelope => "envelope",
            Self::Header => "header",
            Self::Delivery => "delivery",
            Self::Receipt => "receipt",
            Self::Disclosure => "disclosure",
        }
    }
    /// Tamaño máximo del documento serializado.
    fn limit(self) -> usize {
        match self {
            Self::Envelope | Self::Delivery => DELIVERY_LIMIT,
            Self::Header => HEADER_LIMIT,
            Self::Receipt => RECEIPT_LIMIT,
            Self::Disclosure => DISCLOSURE_LIMIT,
        }
    }
    /// Reglas que el esquema no expresa.
    fn validate(self, value: &Value) -> Result<(), Rejection> {
        match self {
            Self::Envelope => envelope::validate(value),
            Self::Delivery => delivery::validate(value),
            Self::Receipt => receipt::validate(value),
            Self::Disclosure => disclosure::validate(value),
            Self::Header => Ok(()),
        }
    }
}

/// Rechazo estructural con lo necesario para registrarlo una sola vez.
struct Rejection {
    error: Error,
    /// Límite superado, cuando esa fue la causa.
    limit: Option<usize>,
    reason: Option<&'static str>,
    /// Un documento anidado ya dejó constancia de este rechazo.
    logged: bool,
}
impl From<Error> for Rejection {
    fn from(error: Error) -> Self {
        Self {
            error,
            limit: None,
            reason: None,
            logged: false,
        }
    }
}
fn over(limit: usize) -> Rejection {
    Rejection {
        limit: Some(limit),
        ..Error::Limit.into()
    }
}
fn nested(error: Error) -> Rejection {
    Rejection {
        logged: true,
        ..error.into()
    }
}
fn because(reason: &'static str, error: Error) -> Rejection {
    Rejection {
        reason: Some(reason),
        ..error.into()
    }
}

/// Un documento del formato tal como lo guarda una instantánea: son JSON o
/// JWT compactos, texto UTF-8, y se guardan como texto dentro de ella.
pub(crate) fn stored_text(document: &[u8]) -> Result<String, Error> {
    String::from_utf8(document.to_vec()).map_err(|_| Error::Format)
}

/// Devuelve JSON no verificado. No debe proyectarse a una vista de mensajes.
pub(crate) fn read_document(document: Document, bytes: &[u8]) -> Result<Value, Error> {
    match read_inner(document, bytes) {
        Ok(value) => {
            // Las revelaciones se leen una vez por línea: no dejan evento propio,
            // ni siquiera en TRACE, para no describir la longitud de cada mensaje.
            if !matches!(document, Document::Disclosure) {
                tracing::trace!(
                    target: LOG_TARGET,
                    event_name = "document.read",
                    kind = document.token(),
                    bytes = bytes.len(),
                    "Documento con estructura válida"
                );
            }
            Ok(value)
        }
        Err(rejection) => {
            if !rejection.logged {
                // Una revelación es un solo mensaje (sal, alias y texto): su
                // tamaño no sale, igual que no deja evento cuando es válida.
                let size = (!matches!(document, Document::Disclosure)).then_some(bytes.len());
                tracing::debug!(
                    target: LOG_TARGET,
                    event_name = "document.rejected",
                    error_code = rejection.error.code(),
                    kind = document.token(),
                    bytes = size,
                    limit = rejection.limit,
                    reason = rejection.reason,
                    "Documento rechazado por su estructura"
                );
            }
            Err(rejection.error)
        }
    }
}

fn read_inner(document: Document, bytes: &[u8]) -> Result<Value, Rejection> {
    let limit = document.limit();
    if bytes.len() > limit {
        return Err(over(limit));
    }
    let value =
        strict::parse_classified(bytes).map_err(|flaw| because(flaw.reason(), Error::Format))?;
    let schema = Schema::of(document, &value)?;
    if matches!(document, Document::Envelope) {
        envelope::check_request_size(&value, bytes.len())?;
    }
    if !schema.is_valid(&value) {
        return Err(because("schema", Error::Format));
    }
    document.validate(&value)?;
    Ok(value)
}

/// Decodifica base64url canónico, sin relleno, con tamaño máximo o exacto.
fn decode(text: &str, limit: usize, exact: Option<usize>) -> Result<Vec<u8>, Rejection> {
    let bytes = BASE64_URL_SAFE_NO_PAD
        .decode(text)
        .map_err(|_| because("base64", Error::Format))?;
    if bytes.len() > limit {
        return Err(over(limit));
    }
    // La forma no canónica (relleno, bits sobrantes) ya la rechaza el motor.
    if exact.is_some_and(|size| bytes.len() != size) {
        return Err(because("base64", Error::Format));
    }
    Ok(bytes)
}

/// Decodifica un valor de tamaño fijo: resumen, coordenada o firma.
fn decode_exact(text: &str, size: usize) -> Result<Vec<u8>, Rejection> {
    decode(text, size, Some(size))
}
