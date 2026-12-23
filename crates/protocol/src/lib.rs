//! Lectura estructural v1. Ningún resultado de este módulo acredita una firma.
pub mod app;
pub mod codes;
pub mod desktop;
mod duress;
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
use std::{fmt, sync::LazyLock, time::Instant};

pub const DELIVERY_LIMIT: usize = 12 * 1024 * 1024;
pub const REQUEST_LIMIT: usize = 4096;
/// Tamaños de recibo admitidos en la versión 2: el tramo real se rellena hasta
/// el menor que lo contiene.
pub const BUCKETS: [u16; 5] = [16, 32, 64, 128, 256];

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
    Filler,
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
            Self::Filler => "PROTO_FILLER",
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
            Self::Filler => "Esa posición es de relleno: no hay ningún mensaje que compartir",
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

/// Los cinco contratos v1, en el orden de [`Document`], y los tres que cambian
/// en la versión 2 (sobre, entrega y recibo).
static VALIDATORS: LazyLock<[jsonschema::Validator; 8]> = LazyLock::new(|| {
    let started = Instant::now();
    let validators = [
        include_str!("../../../schemas/envelope.schema.json"),
        include_str!("../../../schemas/header.schema.json"),
        include_str!("../../../schemas/delivery.schema.json"),
        include_str!("../../../schemas/receipt.schema.json"),
        include_str!("../../../schemas/disclosure.schema.json"),
        include_str!("../../../schemas/envelope-v2.schema.json"),
        include_str!("../../../schemas/delivery-v2.schema.json"),
        include_str!("../../../schemas/receipt-v2.schema.json"),
    ]
    .map(|schema| {
        let schema: Value = serde_json::from_str(schema).expect("Esquema integrado válido");
        jsonschema::meta::validate(&schema).expect("Contrato JSON Schema 2020-12 válido");
        jsonschema::validator_for(&schema).expect("Contrato integrado compilable sin red")
    });
    tracing::debug!(
        event_name = "schema.initialized",
        count = validators.len(),
        duration_ms = elapsed_ms(started),
        "Esquemas integrados compilados"
    );
    validators
});

pub(crate) fn elapsed_ms(started: Instant) -> u64 {
    u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX)
}

/// Devuelve JSON no verificado. No debe proyectarse a una vista de mensajes.
pub fn read_document(document: Document, bytes: &[u8]) -> Result<Value, Error> {
    match read_inner(document, bytes) {
        Ok(value) => {
            // Las revelaciones se leen una vez por línea: no dejan evento propio,
            // ni siquiera en TRACE, para no describir la longitud de cada mensaje.
            if !matches!(document, Document::Disclosure) {
                tracing::trace!(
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
    let limit = match document {
        Document::Envelope => DELIVERY_LIMIT,
        Document::Header => 1024,
        Document::Delivery => DELIVERY_LIMIT,
        Document::Receipt => 256 * 1024,
        Document::Disclosure => 32 * 1024,
    };
    if bytes.len() > limit {
        return Err(over(limit));
    }
    let value = strict::parse_classified(bytes).map_err(|reason| because(reason, Error::Format))?;
    // Fuera de la versión 1 solo se admiten las combinaciones que este lector
    // implementa: sobre v2 `initial` o `grant`, entrega v2 y recibo v2. La
    // petición no tiene versión 2. Todo lo demás es de otra versión.
    let mut validator = document as usize;
    if matches!(
        document,
        Document::Envelope | Document::Delivery | Document::Receipt
    ) && let Some(version) = value.get("v").and_then(Value::as_u64)
        && version != 1
    {
        let kind = value.get("kind").and_then(Value::as_str);
        validator = match document {
            Document::Envelope if version == 2 && matches!(kind, Some("initial" | "grant")) => 5,
            Document::Delivery if version == 2 => 6,
            Document::Receipt if version == 2 => 7,
            _ => return Err(Error::Version.into()),
        };
    }
    if matches!(document, Document::Envelope)
        && value.get("kind").and_then(Value::as_str) == Some("request")
        && bytes.len() > REQUEST_LIMIT
    {
        return Err(over(REQUEST_LIMIT));
    }
    if !VALIDATORS[validator].is_valid(&value) {
        return Err(because("schema", Error::Format));
    }
    match document {
        Document::Envelope => {
            if let Some(key) = value.get("key") {
                decode(key["x"].as_str().ok_or(Error::Format)?, 32, Some(32))?;
                decode(key["y"].as_str().ok_or(Error::Format)?, 32, Some(32))?;
            }
            if let Some(delivery) = value.get("delivery") {
                read_compact(delivery.as_str().ok_or(Error::Format)?).map_err(nested)?;
            }
            if let Some(id) = value.get("receiptId") {
                decode(id.as_str().ok_or(Error::Format)?, 32, Some(32))?;
            }
        }
        Document::Delivery => {
            let slots = value["slots"].as_array().ok_or(Error::Format)?;
            if slots.windows(2).any(|s| s[0].as_u64() >= s[1].as_u64()) {
                return Err(because("slot_order", Error::Profile));
            }
            decode(
                value["receiptId"].as_str().ok_or(Error::Format)?,
                32,
                Some(32),
            )?;
            let presentation = value["presentation"].as_str().ok_or(Error::Format)?;
            if presentation.len() > 8 * 1024 * 1024 {
                return Err(over(8 * 1024 * 1024));
            }
            let mut parts = presentation.split('~');
            let receipt = parts.next().ok_or(Error::Format)?;
            if receipt.len() > 256 * 1024 {
                return Err(over(256 * 1024));
            }
            read_compact(receipt).map_err(nested)?;
            for disclosure in parts.filter(|p| !p.is_empty()) {
                if disclosure.len() > 32 * 1024 {
                    return Err(over(32 * 1024));
                }
                let bytes = decode(disclosure, 32 * 1024, None)?;
                read_document(Document::Disclosure, &bytes).map_err(nested)?;
            }
        }
        Document::Receipt => {
            let n = value["n"].as_u64().ok_or(Error::Format)?;
            if value.as_object().ok_or(Error::Format)?.len() != n as usize + 4 {
                return Err(because("claim_count", Error::Profile));
            }
            let mut digests = std::collections::HashSet::new();
            for slot in 1..=n {
                let digest = value[format!("m{slot:03}")]["_sd"][0]
                    .as_str()
                    .ok_or(because("digest", Error::Profile))?;
                decode(digest, 32, Some(32))?;
                if !digests.insert(digest) {
                    return Err(because("digest", Error::Profile));
                }
            }
        }
        Document::Disclosure => {
            let salt = decode(value[0].as_str().ok_or(Error::Format)?, 64, None)?;
            if salt.len() < 16 {
                return Err(because("salt", Error::Profile));
            }
            let text = value[2]["text"].as_str().ok_or(Error::Format)?;
            if text.len() > 8192 {
                return Err(over(8192));
            }
            if text.trim().is_empty() || text.contains(['\0', '\r']) {
                return Err(because("text", Error::Profile));
            }
        }
        Document::Header => {}
    }
    Ok(value)
}

fn decode(text: &str, limit: usize, exact: Option<usize>) -> Result<Vec<u8>, Rejection> {
    let bytes = BASE64_URL_SAFE_NO_PAD
        .decode(text)
        .map_err(|_| because("base64", Error::Format))?;
    if bytes.len() > limit {
        return Err(over(limit));
    }
    if exact.is_some_and(|n| bytes.len() != n) || BASE64_URL_SAFE_NO_PAD.encode(&bytes) != text {
        return Err(because("base64", Error::Format));
    }
    Ok(bytes)
}

/// Separa un JWS sin verificar su firma ni interpretar el contenido como fiable.
pub fn read_compact(compact: &str) -> Result<(Value, Vec<u8>), Error> {
    compact_inner(compact).map_err(|rejection| {
        if !rejection.logged {
            tracing::debug!(
                event_name = "document.rejected",
                error_code = rejection.error.code(),
                kind = "compact",
                bytes = compact.len(),
                limit = rejection.limit,
                reason = rejection.reason,
                "Documento rechazado por su estructura"
            );
        }
        rejection.error
    })
}

fn compact_inner(compact: &str) -> Result<(Value, Vec<u8>), Rejection> {
    if compact.len() > DELIVERY_LIMIT {
        return Err(over(DELIVERY_LIMIT));
    }
    let parts: Vec<_> = compact.split('.').collect();
    if parts.len() != 3 {
        return Err(because("segments", Error::Format));
    }
    if parts[0].len() > 1366 {
        return Err(over(1366));
    }
    let header = decode(parts[0], 1024, None)?;
    let header = read_document(Document::Header, &header).map_err(nested)?;
    let payload = decode(parts[1], DELIVERY_LIMIT, None)?;
    decode(parts[2], 64, Some(64))?;
    Ok((header, payload))
}

#[cfg(test)]
mod tests {
    use super::*;
    use sealedlines_diagnostics::testing::{capture, named};
    const INITIAL: &[u8] = include_bytes!("../../../examples/interop/01-inicial.slines");

    #[test]
    fn log_document_rejection_once_with_kind_and_cause() {
        let long = format!(
            r#"{{"v":1,"kind":"request","relleno":"{}"}}"#,
            "CENTINELA".repeat(600)
        );
        let deep = format!("{}0{}", "[".repeat(13), "]".repeat(13));
        for (document, bytes, code, kind, limit, reason) in [
            (
                Document::Header,
                [b'a'; 1025].as_slice(),
                "PROTO_LIMIT",
                "header",
                Some(1024),
                None,
            ),
            (
                Document::Envelope,
                long.as_bytes(),
                "PROTO_LIMIT",
                "envelope",
                Some(REQUEST_LIMIT),
                None,
            ),
            (
                Document::Envelope,
                br#"{"v":2,"kind":"CENTINELA"}"#,
                "PROTO_VERSION",
                "envelope",
                None,
                None,
            ),
            (
                Document::Envelope,
                br#"{"v":1,"kind":"CENTINELA"}"#,
                "PROTO_FORMAT",
                "envelope",
                None,
                Some("schema"),
            ),
            (
                Document::Receipt,
                br#"{"CENTINELA":1,"CENTINELA":2}"#,
                "PROTO_FORMAT",
                "receipt",
                None,
                Some("duplicate_key"),
            ),
            (
                Document::Disclosure,
                deep.as_bytes(),
                "PROTO_FORMAT",
                "disclosure",
                None,
                Some("depth"),
            ),
            (
                Document::Delivery,
                br#"["CENTINELA""#,
                "PROTO_FORMAT",
                "delivery",
                None,
                Some("syntax"),
            ),
        ] {
            let (result, events) = capture(|| read_document(document, bytes).map(|_| ()));
            assert_eq!(result.unwrap_err().code(), code);
            assert_eq!(events.len(), 1, "{kind} {code}");
            let event = named(&events, "document.rejected")[0];
            assert_eq!(event["level"], "DEBUG");
            assert_eq!(event["error_code"], code);
            assert_eq!(event["kind"], kind);
            if kind == "disclosure" {
                assert!(event.get("bytes").is_none(), "{event}");
            } else {
                assert_eq!(event["bytes"], bytes.len());
            }
            assert_eq!(
                event.get("limit").and_then(Value::as_u64),
                limit.map(|l| l as u64)
            );
            assert_eq!(event.get("reason").and_then(Value::as_str), reason);
            let line = event.to_string();
            assert!(!line.contains("CENTINELA") && !line.contains("[redacted]"));
        }
    }
    #[test]
    fn log_rejected_disclosure_never_reports_its_size() {
        // Una revelación con el texto vacío y otra que supera su límite.
        let salt = BASE64_URL_SAFE_NO_PAD.encode([7; 16]);
        let empty = format!(r#"["{salt}","m001",{{"alias":"A","text":" "}}]"#);
        let long = format!(
            r#"["{salt}","m001",{{"alias":"A","text":"{}"}}]"#,
            "é".repeat(5000)
        );
        let huge = vec![b' '; 32 * 1024 + 1];
        for (bytes, code) in [
            (empty.as_bytes(), "PROTO_PROFILE"),
            (long.as_bytes(), "PROTO_LIMIT"),
            (huge.as_slice(), "PROTO_LIMIT"),
            (b"[".as_slice(), "PROTO_FORMAT"),
        ] {
            let (result, events) =
                capture(|| read_document(Document::Disclosure, bytes).map(|_| ()));
            assert_eq!(result.unwrap_err().code(), code);
            let rejected = named(&events, "document.rejected");
            assert_eq!(rejected.len(), 1, "{code}");
            assert_eq!(rejected[0]["kind"], "disclosure");
            assert_eq!(rejected[0]["error_code"], code);
            assert!(rejected[0].get("bytes").is_none(), "{}", rejected[0]);
            // Los tamaños cortos coincidirían por azar con la fecha del evento.
            let size = bytes.len().to_string();
            assert!(
                size.len() < 4 || !rejected[0].to_string().contains(&size),
                "el tamaño del mensaje no puede salir"
            );
        }
        // Los demás documentos conservan su tamaño.
        let (_, events) = capture(|| read_document(Document::Envelope, b"{}").map(|_| ()));
        assert_eq!(named(&events, "document.rejected")[0]["bytes"], 2);
    }
    #[test]
    fn log_nested_rejection_is_reported_by_the_innermost_document() {
        // Cabecera JOSE con un campo que el esquema no admite.
        let header = BASE64_URL_SAFE_NO_PAD.encode(br#"{"alg":"ES256","CENTINELA":1}"#);
        let compact = format!("{header}.e30.{}", BASE64_URL_SAFE_NO_PAD.encode([0; 64]));
        let mut envelope: Value = serde_json::from_slice(INITIAL).unwrap();
        envelope["delivery"] = compact.into();
        let bytes = serde_json::to_vec(&envelope).unwrap();
        let (result, events) = capture(|| read_document(Document::Envelope, &bytes).map(|_| ()));
        assert!(result.is_err());
        let rejected = named(&events, "document.rejected");
        assert_eq!(rejected.len(), 1);
        assert_eq!(rejected[0]["kind"], "header");
        assert!(
            !serde_json::to_string(&events)
                .unwrap()
                .contains("CENTINELA")
        );

        let (result, events) = capture(|| read_compact("a.b").map(|_| ()));
        assert_eq!(result, Err(Error::Format));
        assert_eq!(events.len(), 1);
        assert_eq!(events[0]["kind"], "compact");
        assert_eq!(events[0]["reason"], "segments");
        assert_eq!(events[0]["bytes"], 3);
    }
    #[test]
    fn log_valid_documents_only_at_trace_and_never_per_disclosure() {
        let (result, events) = capture(|| read_document(Document::Envelope, INITIAL).map(|_| ()));
        assert!(result.is_ok());
        let read = named(&events, "document.read");
        assert!(!read.is_empty());
        for event in &events {
            if event["event_name"] != "schema.initialized" {
                assert_eq!(event["level"], "TRACE");
                assert_ne!(event["kind"], "disclosure");
            }
        }
        assert_eq!(read.last().unwrap()["kind"], "envelope");
        assert_eq!(read.last().unwrap()["bytes"], INITIAL.len());
    }
}
