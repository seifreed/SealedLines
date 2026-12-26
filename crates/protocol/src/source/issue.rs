//! Emisión: valida el tramo, genera la clave y firma el recibo.
use super::{LOG_TARGET, Signer, SourceCase, label_is_valid, line_at, public_key};
use crate::{
    Entropy, Error, FrozenLine,
    document::PublicKey,
    entropy,
    format::{self, RECEIPT_TYPE},
    limits::{BUCKETS, PADDED_FORMAT_VERSION},
    line::text_fits,
    viewer::Origin,
};
use affinidi_sd_jwt::{SdHasher, SdJwt, Sha256Hasher, issuer};
use p256::pkcs8::EncodePrivateKey;
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};

/// Sitio del tramo dentro del recibo, con la versión de formato que lo
/// reparte así.
struct Placement {
    /// Versión de formato del recibo.
    version: u8,
    /// Posiciones del recibo.
    total: u16,
    /// Posiciones de relleno que preceden al tramo.
    offset: u16,
}

impl SourceCase {
    /// Emite un recibo v2: el tramo se rellena con resúmenes señuelo hasta el
    /// menor cubo admitido (16, 32, 64, 128 o 256 posiciones) y se coloca en un
    /// desplazamiento aleatorio, de modo que el recibo no revela su tamaño ni dónde empieza.
    /// Es el formato de todo expediente nuevo (decisión 0025); los v1 que
    /// existen se restauran con [`Self::restore`] y conservan su versión. Las
    /// posiciones de la selección y de las peticiones son las del recibo:
    /// [`Self::position_of`] da la de cada mensaje del tramo.
    ///
    /// `entropy` es la fuente de azar de la que salen el desplazamiento, la
    /// clave de emisión y el identificador del emisor. No se le pide nada
    /// para un tramo que no se puede emitir.
    pub fn new_v2(
        lines: Vec<FrozenLine>,
        label: String,
        entropy: &mut dyn Entropy,
    ) -> Result<Self, Error> {
        Self::issue_v2(lines, label, entropy, |slack, entropy| {
            entropy::uniform(entropy, slack).map_err(|_| issuance_failed(IssueStep::Offset))
        })
    }
    /// Emite un recibo v2: el menor cubo que contiene el tramo, con el
    /// desplazamiento que `offset` elige entre las posiciones que sobran.
    pub(super) fn issue_v2(
        lines: Vec<FrozenLine>,
        label: String,
        entropy: &mut dyn Entropy,
        offset: impl FnOnce(u16, &mut dyn Entropy) -> Result<u16, Error>,
    ) -> Result<Self, Error> {
        let version = PADDED_FORMAT_VERSION;
        Self::issue(lines, label, entropy, version, padded_total, offset)
    }
    /// Valida el tramo, lo reparte, genera la clave, firma el recibo y lo
    /// comprueba. `total` da las posiciones del recibo de un tramo de tantos
    /// mensajes, o `None` si el formato no admite uno así; `offset` elige
    /// cuántas de las que sobran preceden al tramo.
    pub(super) fn issue(
        lines: Vec<FrozenLine>,
        label: String,
        entropy: &mut dyn Entropy,
        version: u8,
        total: impl FnOnce(u16) -> Option<u16>,
        offset: impl FnOnce(u16, &mut dyn Entropy) -> Result<u16, Error>,
    ) -> Result<Self, Error> {
        let (count, total) = check_input(&lines, &label, total)?;
        let placement = Placement {
            version,
            total,
            offset: offset(total - count, entropy)?,
        };
        let (signer, key) = generate_key(entropy)?;
        let issuer_id =
            entropy::identifier(entropy).map_err(|_| issuance_failed(IssueStep::IssuerId))?;
        let full = sign_receipt(&lines, &placement, &issuer_id, &signer)?;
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
            offset: placement.offset,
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
            "Emisión firmada y comprobada"
        );
        Ok(result)
    }
}

/// El tramo y el rótulo cumplen los límites del formato. Devuelve el número
/// de mensajes del tramo y el de posiciones del recibo en el que cabe, que
/// nunca es menor.
fn check_input(
    lines: &[FrozenLine],
    label: &str,
    total: impl FnOnce(u16) -> Option<u16>,
) -> Result<(u16, u16), Error> {
    let fitted = u16::try_from(lines.len())
        .ok()
        .filter(|count| *count > 0)
        .and_then(|count| Some((count, total(count)?)))
        .ok_or_else(|| issuance_rejected("line_count"))?;
    if !label_is_valid(label) {
        return Err(issuance_rejected("label"));
    }
    if lines.iter().all(line_is_valid) {
        Ok(fitted)
    } else {
        Err(issuance_rejected("line"))
    }
}

/// Alias de una letra mayúscula y texto visible que cabe en su revelación.
fn line_is_valid(line: &FrozenLine) -> bool {
    matches!(line.alias.as_bytes(), [letter] if letter.is_ascii_uppercase())
        && text_fits(&line.text)
        && !line.text.trim().is_empty()
        && !line.text.contains(['\0', '\r'])
}

/// Clave nueva del expediente: el firmante y su clave pública.
fn generate_key(entropy: &mut dyn Entropy) -> Result<(Signer, PublicKey), Error> {
    let secret =
        entropy::signing_key(entropy).map_err(|_| issuance_failed(IssueStep::KeyGeneration))?;
    let der = secret
        .to_pkcs8_der()
        .map_err(|_| issuance_failed(IssueStep::KeyEncoding))?;
    Ok((Signer::new(der.as_bytes()), public_key(&secret)))
}

/// Menor cubo de la v2 que contiene `count` mensajes; `None` si no cabe en
/// el mayor.
fn padded_total(count: u16) -> Option<u16> {
    BUCKETS.into_iter().find(|bucket| *bucket >= count)
}

/// Firma el recibo: una revelación por mensaje y un señuelo por relleno.
fn sign_receipt(
    lines: &[FrozenLine],
    placement: &Placement,
    issuer_id: &str,
    signer: &Signer,
) -> Result<SdJwt, Error> {
    let Placement {
        version,
        total,
        offset,
    } = *placement;
    let issuer_id = format!("urn:uuid:{issuer_id}");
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
    .map_err(|_| issuance_failed(IssueStep::Receipt))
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

/// Paso de la emisión que no pudo darse. Ninguno depende de lo que la
/// persona preparó: falta el azar o falla una biblioteca.
#[derive(Clone, Copy)]
pub(super) enum IssueStep {
    /// Decidir el desplazamiento del tramo.
    Offset,
    /// Generar la clave de emisión.
    KeyGeneration,
    /// Codificar la clave recién generada para el firmante.
    KeyEncoding,
    /// Generar el identificador del emisor.
    IssuerId,
    /// Firmar el recibo.
    Receipt,
}

impl IssueStep {
    /// Nombre del paso en `issuance.failed`.
    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Offset => "offset",
            Self::KeyGeneration => "key_generation",
            Self::KeyEncoding => "key_encoding",
            Self::IssuerId => "issuer_id",
            Self::Receipt => "sd_jwt_issue",
        }
    }
}

/// La emisión no pudo generarse: fallo propio, no del usuario.
pub(super) fn issuance_failed(step: IssueStep) -> Error {
    tracing::error!(
        target: LOG_TARGET,
        event_name = "issuance.failed",
        error_code = Error::Internal.code(),
        step = step.name(),
        "No se pudo generar la emisión"
    );
    Error::Internal
}

/// La emisión recién firmada no supera la verificación propia: es un defecto
/// del programa, sea cual sea la comprobación que falló. Esa causa consta en
/// el registro y quien llama recibe siempre el fallo interno.
fn self_check_failed(step: &'static str, cause: Error) -> Error {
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
