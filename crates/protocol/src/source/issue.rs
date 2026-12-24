//! Emisión: valida el tramo, genera la clave y firma el recibo.
use super::{LOG_TARGET, Signer, SourceCase, label_is_valid, line_at, public_jwk};
use crate::{
    Entropy, Error, FrozenLine, entropy,
    format::{self, RECEIPT_TYPE},
    limits::{BUCKETS, LINE_LIMIT, PADDED_FORMAT_VERSION, TEXT_LIMIT},
    viewer::Origin,
};
use affinidi_sd_jwt::{SdHasher, SdJwt, Sha256Hasher, issuer};
use jsonwebtoken::EncodingKey;
use p256::pkcs8::EncodePrivateKey;
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};

/// Sitio del tramo dentro del recibo, con la versión de formato que lo
/// reparte así.
pub(super) struct Placement {
    /// Versión de formato del recibo.
    pub(super) version: u8,
    /// Posiciones del recibo.
    pub(super) total: u16,
    /// Posiciones de relleno que preceden al tramo.
    pub(super) offset: u16,
}
impl Placement {
    /// Versión 2: `count` mensajes dentro del menor cubo que los contiene,
    /// tras `offset` posiciones de relleno. El desplazamiento llega decidido
    /// y debe caber: el reparto es determinista.
    fn padded(count: u16, offset: u16) -> Result<Self, Error> {
        let total = padded_total(count).ok_or_else(|| issuance_failed("bucket"))?;
        if offset > total - count {
            return Err(issuance_failed("offset"));
        }
        Ok(Self {
            version: PADDED_FORMAT_VERSION,
            total,
            offset,
        })
    }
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
    /// `entropy` es la fuente de azar de la que salen la clave de emisión,
    /// el identificador del emisor y el desplazamiento.
    pub fn new_v2(
        lines: Vec<FrozenLine>,
        label: String,
        entropy: &mut dyn Entropy,
    ) -> Result<Self, Error> {
        let offset = match padded_slack(lines.len()) {
            Some(slack) => {
                entropy::uniform(entropy, slack).map_err(|_| issuance_failed("offset"))?
            }
            None => 0,
        };
        Self::issue_padded(lines, label, offset, entropy)
    }
    /// Emite un recibo v2 con el tramo tras `offset` posiciones de relleno.
    /// Aquí no entra el azar: quien llama trae el desplazamiento decidido.
    pub(crate) fn issue_padded(
        lines: Vec<FrozenLine>,
        label: String,
        offset: u16,
        entropy: &mut dyn Entropy,
    ) -> Result<Self, Error> {
        Self::issue(lines, label, entropy, |count| {
            Placement::padded(count, offset)
        })
    }
    /// Valida el tramo, genera la clave, firma el recibo y lo comprueba.
    /// `place` reparte las posiciones del recibo una vez validado el tramo.
    pub(super) fn issue(
        lines: Vec<FrozenLine>,
        label: String,
        entropy: &mut dyn Entropy,
        place: impl FnOnce(u16) -> Result<Placement, Error>,
    ) -> Result<Self, Error> {
        let count = check_input(&lines, &label)?;
        let (signer, key) = generate_key(entropy)?;
        let placement = place(count)?;
        let Placement {
            version,
            total,
            offset,
        } = placement;
        let issuer_id = entropy::identifier(entropy).map_err(|_| issuance_failed("issuer_id"))?;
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
            "Emisión firmada y comprobada"
        );
        Ok(result)
    }
}

/// El tramo y el rótulo cumplen los límites del formato. Devuelve el número
/// de mensajes del tramo.
fn check_input(lines: &[FrozenLine], label: &str) -> Result<u16, Error> {
    let count = u16::try_from(lines.len())
        .ok()
        .filter(|count| (1..=LINE_LIMIT).contains(&usize::from(*count)))
        .ok_or_else(|| issuance_rejected("line_count"))?;
    if !label_is_valid(label) {
        return Err(issuance_rejected("label"));
    }
    if lines.iter().all(line_is_valid) {
        Ok(count)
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
fn generate_key(entropy: &mut dyn Entropy) -> Result<(Signer, Value), Error> {
    let secret = entropy::signing_key(entropy).map_err(|_| issuance_failed("key_generation"))?;
    let key = public_jwk(&secret).ok_or_else(|| issuance_failed("public_key"))?;
    let der = secret
        .to_pkcs8_der()
        .map_err(|_| issuance_failed("key_encoding"))?;
    let signer = Signer {
        key: EncodingKey::from_ec_der(der.as_bytes()),
    };
    Ok((signer, key))
}

/// Menor cubo de la v2 que contiene `count` mensajes.
fn padded_total(count: u16) -> Option<u16> {
    BUCKETS.into_iter().find(|bucket| *bucket >= count)
}

/// Mayor desplazamiento que admite un tramo de `lines` mensajes en la v2.
pub(super) fn padded_slack(lines: usize) -> Option<u16> {
    let count = u16::try_from(lines).ok()?;
    Some(padded_total(count)? - count)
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
