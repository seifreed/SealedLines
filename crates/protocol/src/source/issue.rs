//! Emisión: valida el tramo, genera la clave y firma el recibo.
use super::{LOG_TARGET, Signer, SourceCase, label_is_valid, line_at, public_jwk};
use crate::{
    Error, FrozenLine, entropy,
    format::{self, RECEIPT_TYPE},
    limits::{BUCKETS, FIRST_FORMAT_VERSION, LINE_LIMIT, PADDED_FORMAT_VERSION, TEXT_LIMIT},
    viewer::Origin,
};
use affinidi_sd_jwt::{SdHasher, SdJwt, Sha256Hasher, issuer};
use jsonwebtoken::EncodingKey;
use p256::pkcs8::EncodePrivateKey;
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};

/// Cómo se reparten las posiciones del recibo.
#[derive(Clone, Copy)]
pub(super) enum Layout {
    /// Versión 1: una posición por mensaje, sin relleno.
    Compact,
    /// Versión 2: el tramo se coloca dentro del menor cubo que lo contiene,
    /// tras `offset` posiciones de relleno. El desplazamiento llega decidido:
    /// el azar no entra en el reparto, que es determinista.
    Padded {
        /// Posiciones de relleno que preceden al tramo.
        offset: u16,
    },
}
impl Layout {
    /// Versión de formato del recibo que produce.
    fn version(self) -> u8 {
        match self {
            Self::Compact => FIRST_FORMAT_VERSION,
            Self::Padded { .. } => PADDED_FORMAT_VERSION,
        }
    }
}

/// Sitio del tramo dentro del recibo.
struct Placement {
    /// Posiciones del recibo.
    total: u16,
    /// Posiciones de relleno que preceden al tramo.
    offset: u16,
}

impl SourceCase {
    /// Emite un recibo v1: una posición por mensaje, numeradas desde 1. La
    /// aplicación ya no crea expedientes así (decisión 0025); los que existen
    /// se restauran con [`Self::restore`] y conservan su versión. Queda para
    /// los ejemplos congelados de la v1, la medida y las pruebas.
    pub fn new(lines: Vec<FrozenLine>, label: String) -> Result<Self, Error> {
        Self::issue(lines, label, Layout::Compact)
    }
    /// Emite un recibo v2: el tramo se rellena con resúmenes señuelo hasta el
    /// menor cubo admitido (16, 32, 64, 128 o 256 posiciones) y se coloca en un
    /// desplazamiento aleatorio, de modo que el recibo no revela su tamaño ni dónde empieza.
    /// Es el formato de todo expediente nuevo (decisión 0025). Las posiciones
    /// de la selección y de las peticiones son las del recibo:
    /// [`Self::position_of`] da la de cada mensaje del tramo.
    pub fn new_v2(lines: Vec<FrozenLine>, label: String) -> Result<Self, Error> {
        let offset = padded_slack(lines.len()).map_or(0, entropy::uniform);
        Self::issue(lines, label, Layout::Padded { offset })
    }
    /// Valida el tramo, genera la clave, firma el recibo y lo comprueba.
    pub(super) fn issue(
        lines: Vec<FrozenLine>,
        label: String,
        layout: Layout,
    ) -> Result<Self, Error> {
        check_input(&lines, &label)?;
        let started = crate::metrics::start();
        let (signer, key) = generate_key()?;
        let Placement { total, offset } = place(lines.len(), layout)?;
        let version = layout.version();
        let full = sign_receipt(&lines, version, total, offset, &signer)?;
        let receipt_id = Sha256Hasher.hash_b64(full.jws.as_bytes());
        let result = Self {
            label,
            lines,
            signer,
            key,
            full,
            receipt_id,
            exposed: BTreeSet::new(),
            denied: BTreeSet::new(),
            request_history: BTreeMap::new(),
            initial: None,
            grants: BTreeMap::new(),
            revision: 0,
            version,
            offset,
            total,
        };
        // Comprueba toda la emisión sin publicar ni autorizar ninguna posición.
        result
            .self_check(&result.real_positions(), Origin::External)
            .map_err(|failure| self_check_failed(failure.step.name(), failure.error))?;
        tracing::info!(
            target: LOG_TARGET,
            event_name = "issuance.created",
            entries = result.lines.len(),
            duration_ms = started.elapsed_ms(),
            "Emisión firmada y comprobada"
        );
        Ok(result)
    }
}

/// El tramo y el rótulo cumplen los límites del formato.
fn check_input(lines: &[FrozenLine], label: &str) -> Result<(), Error> {
    if lines.is_empty() || lines.len() > LINE_LIMIT {
        return Err(issuance_rejected("line_count"));
    }
    if !label_is_valid(label) {
        return Err(issuance_rejected("label"));
    }
    if lines.iter().all(line_is_valid) {
        Ok(())
    } else {
        Err(issuance_rejected("line"))
    }
}

/// Alias de una letra mayúscula y texto visible dentro del límite.
fn line_is_valid(line: &FrozenLine) -> bool {
    matches!(line.alias.as_bytes(), [letter] if letter.is_ascii_uppercase())
        && !line.text.is_empty()
        && line.text.len() <= TEXT_LIMIT
        && !line.text.trim().is_empty()
        && !line.text.contains(['\0', '\r'])
}

/// Clave nueva del expediente: el firmante y su clave pública.
fn generate_key() -> Result<(Signer, Value), Error> {
    let secret = entropy::signing_key().ok_or_else(|| issuance_failed("key_generation"))?;
    let key = public_jwk(&secret).ok_or_else(|| issuance_failed("public_key"))?;
    let der = secret
        .to_pkcs8_der()
        .map_err(|_| issuance_failed("key_encoding"))?;
    let signer = Signer {
        key: EncodingKey::from_ec_der(der.as_bytes()),
    };
    Ok((signer, key))
}

/// Tamaño del recibo y desplazamiento del tramo. La v1 no rellena; la v2
/// usa el menor cubo que contiene el tramo y el desplazamiento pedido, que
/// debe caber.
fn place(lines: usize, layout: Layout) -> Result<Placement, Error> {
    let count = u16::try_from(lines).map_err(|_| issuance_rejected("line_count"))?;
    match layout {
        Layout::Compact => Ok(Placement {
            total: count,
            offset: 0,
        }),
        Layout::Padded { offset } => {
            let total = padded_total(count).ok_or_else(|| issuance_failed("bucket"))?;
            if offset > total - count {
                return Err(issuance_failed("offset"));
            }
            Ok(Placement { total, offset })
        }
    }
}

/// Menor cubo de la v2 que contiene `count` mensajes.
fn padded_total(count: u16) -> Option<u16> {
    BUCKETS.into_iter().find(|bucket| *bucket >= count)
}

/// Mayor desplazamiento que admite un tramo de `lines` mensajes en la v2.
fn padded_slack(lines: usize) -> Option<u16> {
    let count = u16::try_from(lines).ok()?;
    Some(padded_total(count)? - count)
}

/// Firma el recibo: una revelación por mensaje y un señuelo por relleno.
fn sign_receipt(
    lines: &[FrozenLine],
    version: u8,
    total: u16,
    offset: u16,
    signer: &Signer,
) -> Result<SdJwt, Error> {
    let issuer_id = format!("urn:uuid:{}", entropy::identifier());
    let mut claims = Map::new();
    claims.insert(format::VERSION.into(), version.into());
    claims.insert(format::RECEIPT_ISSUER.into(), issuer_id.into());
    claims.insert(format::RECEIPT_TOTAL.into(), total.into());
    let mut frame = Map::new();
    for position in 1..=total {
        let name = format::claim_name(position);
        match line_at(lines, offset, position) {
            Some(line) => {
                let message = json!({format::LINE_ALIAS: line.alias, format::LINE_TEXT: line.text});
                claims.insert(name.clone(), json!({&name: message}));
                frame.insert(name.clone(), json!({"_sd": [name]}));
            }
            // Relleno: un resumen señuelo de la biblioteca (RFC 9901 §4.2.5),
            // con la misma forma que una posición real sin revelar.
            None => {
                claims.insert(name.clone(), json!({}));
                frame.insert(name, json!({"_sd_decoy": 1}));
            }
        }
    }
    issuer::issue_with_typ(
        &Value::Object(claims),
        &Value::Object(frame),
        signer,
        &Sha256Hasher,
        None,
        RECEIPT_TYPE,
    )
    .map_err(|_| issuance_failed("sd_jwt_issue"))
}

/// Lo que la persona preparó no puede emitirse.
fn issuance_rejected(reason: &'static str) -> Error {
    tracing::warn!(
        target: LOG_TARGET,
        event_name = "issuance.rejected",
        error_code = Error::Draft.code(),
        reason,
        "Tramo no apto para emitir"
    );
    Error::Draft
}

/// La emisión no pudo generarse: fallo propio, no del usuario.
fn issuance_failed(step: &'static str) -> Error {
    tracing::error!(
        target: LOG_TARGET,
        event_name = "issuance.failed",
        error_code = Error::Internal.code(),
        step,
        "No se pudo generar la emisión"
    );
    Error::Internal
}

/// La emisión recién firmada no supera la verificación propia: es un defecto
/// del programa, sea cual sea la comprobación que falló. Esa causa consta en
/// el registro y quien llama recibe siempre el fallo interno.
pub(super) fn self_check_failed(step: &'static str, cause: Error) -> Error {
    tracing::error!(
        target: LOG_TARGET,
        event_name = "issuance.self_check_failed",
        error_code = Error::Internal.code(),
        error_type = cause.code(),
        step,
        "La emisión recién firmada no supera la comprobación propia"
    );
    Error::Internal
}
