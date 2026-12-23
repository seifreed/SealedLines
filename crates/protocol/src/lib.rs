//! Lectura estructural v1. Ningún resultado de este módulo acredita una firma.
pub mod app;
pub mod desktop;
mod privacy;
mod source;
mod strict;
pub mod transcript;
pub mod vault;
mod viewer;
pub use source::{FrozenLine, SourceCase, SourcePreview};
pub use viewer::{
    Comparison, ImportResult, VerifiedDelivery, ViewerCase, VisibleLine, verify_initial,
};

use base64::{Engine, prelude::BASE64_URL_SAFE_NO_PAD};
use serde_json::Value;
use std::{fmt, sync::LazyLock};

pub const DELIVERY_LIMIT: usize = 12 * 1024 * 1024;
pub const REQUEST_LIMIT: usize = 4096;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    Format,
    Version,
    Limit,
    Profile,
    Signature,
    UnknownReceipt,
    ReceiptConflict,
    CompareMismatch,
    RequestMismatch,
    AlreadyExposed,
    StalePreview,
    ConsentRequired,
}

impl Error {
    /// Código estable para diagnóstico; no contiene datos del usuario.
    pub fn code(self) -> &'static str {
        match self {
            Self::Format => "PROTO_FORMAT",
            Self::Version => "PROTO_VERSION",
            Self::Limit => "PROTO_LIMIT",
            Self::Profile => "PROTO_PROFILE",
            Self::Signature => "PROTO_SIGNATURE",
            Self::UnknownReceipt => "PROTO_UNKNOWN_RECEIPT",
            Self::ReceiptConflict => "PROTO_RECEIPT_CONFLICT",
            Self::CompareMismatch => "PROTO_COMPARE_MISMATCH",
            Self::RequestMismatch => "PROTO_REQUEST_MISMATCH",
            Self::AlreadyExposed => "PROTO_ALREADY_EXPOSED",
            Self::StalePreview => "PROTO_STALE_PREVIEW",
            Self::ConsentRequired => "PROTO_CONSENT_REQUIRED",
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Format => "No se puede leer esta entrega",
            Self::Version => "Formato de otra versión",
            Self::Limit => "El archivo supera el límite admitido",
            Self::Profile => "No se pudo comprobar el perfil",
            Self::Signature => "No se pudo comprobar la entrega",
            Self::UnknownReceipt => "Falta la entrega inicial de este caso",
            Self::ReceiptConflict => "La referencia difiere de la que conservas",
            Self::CompareMismatch => "Los identificadores no coinciden. Confírmalo con la fuente",
            Self::RequestMismatch => "No hay una petición pendiente que corresponda a este mensaje",
            Self::AlreadyExposed => "Esa posición ya está autorizada en este expediente",
            Self::StalePreview => "Vuelve a revisar la selección",
            Self::ConsentRequired => "Confirma que todo el tramo quedará visible",
        })
    }
}
impl std::error::Error for Error {}

#[derive(Clone, Copy)]
pub enum Document {
    Envelope,
    Header,
    Delivery,
    Receipt,
    Disclosure,
}

static VALIDATORS: LazyLock<[jsonschema::Validator; 5]> = LazyLock::new(|| {
    [
        include_str!("../../../schemas/envelope.schema.json"),
        include_str!("../../../schemas/header.schema.json"),
        include_str!("../../../schemas/delivery.schema.json"),
        include_str!("../../../schemas/receipt.schema.json"),
        include_str!("../../../schemas/disclosure.schema.json"),
    ]
    .map(|schema| {
        let schema: Value = serde_json::from_str(schema).expect("Esquema integrado válido");
        jsonschema::meta::validate(&schema).expect("Contrato JSON Schema 2020-12 válido");
        jsonschema::validator_for(&schema).expect("Contrato integrado compilable sin red")
    })
});

/// Devuelve JSON no verificado. No debe proyectarse a una vista de mensajes.
pub fn read_document(document: Document, bytes: &[u8]) -> Result<Value, Error> {
    let limit = match document {
        Document::Envelope => DELIVERY_LIMIT,
        Document::Header => 1024,
        Document::Delivery => DELIVERY_LIMIT,
        Document::Receipt => 256 * 1024,
        Document::Disclosure => 32 * 1024,
    };
    if bytes.len() > limit {
        return Err(Error::Limit);
    }
    let value = strict::parse(bytes)?;
    if matches!(
        document,
        Document::Envelope | Document::Delivery | Document::Receipt
    ) && value
        .get("v")
        .and_then(Value::as_u64)
        .is_some_and(|v| v != 1)
    {
        return Err(Error::Version);
    }
    if matches!(document, Document::Envelope)
        && value.get("kind").and_then(Value::as_str) == Some("request")
        && bytes.len() > REQUEST_LIMIT
    {
        return Err(Error::Limit);
    }
    if !VALIDATORS[document as usize].is_valid(&value) {
        return Err(Error::Format);
    }
    match document {
        Document::Envelope => {
            if let Some(key) = value.get("key") {
                decode(key["x"].as_str().ok_or(Error::Format)?, 32, Some(32))?;
                decode(key["y"].as_str().ok_or(Error::Format)?, 32, Some(32))?;
            }
            if let Some(delivery) = value.get("delivery") {
                read_compact(delivery.as_str().ok_or(Error::Format)?)?;
            }
            if let Some(id) = value.get("receiptId") {
                decode(id.as_str().ok_or(Error::Format)?, 32, Some(32))?;
            }
        }
        Document::Delivery => {
            let slots = value["slots"].as_array().ok_or(Error::Format)?;
            if slots.windows(2).any(|s| s[0].as_u64() >= s[1].as_u64()) {
                return Err(Error::Profile);
            }
            decode(
                value["receiptId"].as_str().ok_or(Error::Format)?,
                32,
                Some(32),
            )?;
            let presentation = value["presentation"].as_str().ok_or(Error::Format)?;
            if presentation.len() > 8 * 1024 * 1024 {
                return Err(Error::Limit);
            }
            let mut parts = presentation.split('~');
            let receipt = parts.next().ok_or(Error::Format)?;
            if receipt.len() > 256 * 1024 {
                return Err(Error::Limit);
            }
            read_compact(receipt)?;
            for disclosure in parts.filter(|p| !p.is_empty()) {
                if disclosure.len() > 32 * 1024 {
                    return Err(Error::Limit);
                }
                let bytes = decode(disclosure, 32 * 1024, None)?;
                read_document(Document::Disclosure, &bytes)?;
            }
        }
        Document::Receipt => {
            let n = value["n"].as_u64().ok_or(Error::Format)?;
            if value.as_object().ok_or(Error::Format)?.len() != n as usize + 4 {
                return Err(Error::Profile);
            }
            let mut digests = std::collections::HashSet::new();
            for slot in 1..=n {
                let digest = value[format!("m{slot:03}")]["_sd"][0]
                    .as_str()
                    .ok_or(Error::Profile)?;
                decode(digest, 32, Some(32))?;
                if !digests.insert(digest) {
                    return Err(Error::Profile);
                }
            }
        }
        Document::Disclosure => {
            let salt = decode(value[0].as_str().ok_or(Error::Format)?, 64, None)?;
            if salt.len() < 16 {
                return Err(Error::Profile);
            }
            let text = value[2]["text"].as_str().ok_or(Error::Format)?;
            if text.len() > 8192 {
                return Err(Error::Limit);
            }
            if text.trim().is_empty() || text.contains(['\0', '\r']) {
                return Err(Error::Profile);
            }
        }
        Document::Header => {}
    }
    Ok(value)
}

fn decode(text: &str, limit: usize, exact: Option<usize>) -> Result<Vec<u8>, Error> {
    let bytes = BASE64_URL_SAFE_NO_PAD
        .decode(text)
        .map_err(|_| Error::Format)?;
    if bytes.len() > limit {
        return Err(Error::Limit);
    }
    if exact.is_some_and(|n| bytes.len() != n) || BASE64_URL_SAFE_NO_PAD.encode(&bytes) != text {
        return Err(Error::Format);
    }
    Ok(bytes)
}

/// Separa un JWS sin verificar su firma ni interpretar el contenido como fiable.
pub fn read_compact(compact: &str) -> Result<(Value, Vec<u8>), Error> {
    if compact.len() > DELIVERY_LIMIT {
        return Err(Error::Limit);
    }
    let parts: Vec<_> = compact.split('.').collect();
    if parts.len() != 3 {
        return Err(Error::Format);
    }
    if parts[0].len() > 1366 {
        return Err(Error::Limit);
    }
    let header = decode(parts[0], 1024, None)?;
    let header = read_document(Document::Header, &header)?;
    let payload = decode(parts[1], DELIVERY_LIMIT, None)?;
    decode(parts[2], 64, Some(64))?;
    Ok((header, payload))
}
