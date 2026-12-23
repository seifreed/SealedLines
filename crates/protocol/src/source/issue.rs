//! Emisión: valida el tramo, genera la clave y firma el recibo.
use super::{
    LOG_TARGET, RECEIPT_TYPE, Signer, SourceCase, claim_name, label_is_valid, line_at, public_jwk,
};
use crate::{
    Error, FrozenLine,
    limits::{BUCKETS, FIRST_FORMAT_VERSION, LINE_LIMIT, PADDED_FORMAT_VERSION, TEXT_LIMIT},
    viewer::Origin,
};
use affinidi_sd_jwt::{SdHasher, SdJwt, Sha256Hasher, issuer};
use jsonwebtoken::EncodingKey;
use p256::{SecretKey, elliptic_curve::Generate, pkcs8::EncodePrivateKey};
use rand::RngExt;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

/// Sitio del tramo dentro del recibo.
struct Placement {
    /// Posiciones del recibo.
    total: u16,
    /// Posiciones de relleno que preceden al tramo.
    offset: u16,
}

impl SourceCase {
    /// Emite un recibo v1: una posición por mensaje, numeradas desde 1.
    pub fn new(lines: Vec<FrozenLine>, label: String) -> Result<Self, Error> {
        Self::issue(lines, label, FIRST_FORMAT_VERSION, None)
    }
    /// Emite un recibo v2: el tramo se rellena con resúmenes señuelo hasta el
    /// menor cubo admitido (16, 32, 64, 128 o 256 posiciones) y se coloca en un
    /// desplazamiento aleatorio, de modo que el recibo no revela su tamaño ni dónde empieza.
    /// Las posiciones de la selección y de las peticiones son las del recibo:
    /// consulta [`Self::first_position`].
    pub fn new_v2(lines: Vec<FrozenLine>, label: String) -> Result<Self, Error> {
        Self::issue(lines, label, PADDED_FORMAT_VERSION, None)
    }
    /// `fixed_offset` solo lo fijan las pruebas; en uso real es aleatorio.
    pub(super) fn issue(
        lines: Vec<FrozenLine>,
        label: String,
        version: u8,
        fixed_offset: Option<u16>,
    ) -> Result<Self, Error> {
        check_input(&lines, &label)?;
        let started = crate::metrics::start();
        let (signer, key) = generate_key()?;
        let Placement { total, offset } = place(lines.len(), version, fixed_offset)?;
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
    line.alias.len() == 1
        && line.alias.as_bytes()[0].is_ascii_uppercase()
        && !line.text.is_empty()
        && line.text.len() <= TEXT_LIMIT
        && !line.text.trim().is_empty()
        && !line.text.contains(['\0', '\r'])
}

/// Clave nueva del expediente: el firmante y su clave pública.
fn generate_key() -> Result<(Signer, Value), Error> {
    let secret = SecretKey::try_generate().map_err(|_| issuance_failed("key_generation"))?;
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
/// usa el menor cubo que contiene el tramo y un desplazamiento aleatorio.
fn place(lines: usize, version: u8, fixed_offset: Option<u16>) -> Result<Placement, Error> {
    let count = u16::try_from(lines).map_err(|_| issuance_rejected("line_count"))?;
    if version != PADDED_FORMAT_VERSION {
        return Ok(Placement {
            total: count,
            offset: 0,
        });
    }
    let total = BUCKETS
        .into_iter()
        .find(|bucket| *bucket >= count)
        .ok_or_else(|| issuance_failed("bucket"))?;
    let offset = match fixed_offset {
        Some(offset) if offset <= total - count => offset,
        Some(_) => return Err(issuance_failed("offset")),
        None => uniform(total - count),
    };
    Ok(Placement { total, offset })
}

/// Entero uniforme en `0..=max`, sin sesgo, del generador criptográfico de
/// `rand` sembrado por el sistema.
pub(super) fn uniform(max: u16) -> u16 {
    rand::rng().random_range(0..=max)
}

/// Firma el recibo: una revelación por mensaje y un señuelo por relleno.
fn sign_receipt(
    lines: &[FrozenLine],
    version: u8,
    total: u16,
    offset: u16,
    signer: &Signer,
) -> Result<SdJwt, Error> {
    let mut claims =
        json!({"v":version,"iss":format!("urn:uuid:{}",uuid::Uuid::new_v4()),"n":total});
    let mut frame = json!({});
    for position in 1..=total {
        let name = claim_name(position);
        match line_at(lines, offset, position) {
            Some(line) => {
                claims[&name] = json!({&name:{"alias":line.alias,"text":line.text}});
                frame[&name] = json!({"_sd":[name]});
            }
            // Relleno: un resumen señuelo de la biblioteca (RFC 9901 §4.2.5),
            // con la misma forma que una posición real sin revelar.
            None => {
                claims[&name] = json!({});
                frame[&name] = json!({"_sd_decoy":1});
            }
        }
    }
    issuer::issue_with_typ(&claims, &frame, signer, &Sha256Hasher, None, RECEIPT_TYPE)
        .map_err(|_| issuance_failed("sd_jwt_issue"))
}

/// Datos de entrada que no pueden emitirse.
fn issuance_rejected(reason: &'static str) -> Error {
    tracing::warn!(
        target: LOG_TARGET,
        event_name = "issuance.rejected",
        error_code = Error::Profile.code(),
        reason,
        "Tramo no apto para emitir"
    );
    Error::Profile
}

/// La emisión no pudo generarse: fallo propio, no del usuario.
fn issuance_failed(step: &'static str) -> Error {
    tracing::error!(
        target: LOG_TARGET,
        event_name = "issuance.failed",
        error_code = Error::Profile.code(),
        step,
        "No se pudo generar la emisión"
    );
    Error::Profile
}

/// La emisión recién firmada no supera la verificación propia: es un defecto.
fn self_check_failed(step: &'static str, error: Error) -> Error {
    tracing::error!(
        target: LOG_TARGET,
        event_name = "issuance.self_check_failed",
        error_code = error.code(),
        step,
        "La emisión recién firmada no supera la comprobación propia"
    );
    error
}
