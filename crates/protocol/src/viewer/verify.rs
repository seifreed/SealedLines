//! Verificación de una entrega: firma exterior, recibo SD-JWT y selección
//! revelada.
//!
//! El orden de las comprobaciones es parte del contrato: decide qué error
//! recibe quien llama y qué `step` y `reason` lleva `signature.rejected`.
use super::{DeliveryKind, LOG_TARGET, Origin, RevealedLine, VerifiedDelivery};
use crate::{
    Document, Error,
    limits::{FIRST_FORMAT_VERSION, PADDED_FORMAT_VERSION},
    read_compact, read_document,
};
use affinidi_sd_jwt::{
    JwtVerifier, SdHasher, SdJwt, SdJwtError, Sha256Hasher, VerificationOptions, verifier,
};
use jsonwebtoken::{Algorithm, DecodingKey, Validation, errors::ErrorKind};
use serde_json::Value;
use std::collections::BTreeMap;

/// Comprueba una entrega inicial que llega de fuera.
pub fn verify_initial(bytes: &[u8]) -> Result<VerifiedDelivery, Error> {
    verify_initial_from(bytes, Origin::External)
}

/// Comprueba de nuevo una entrega que este mismo equipo guardó, con la clave
/// de su recibo. Un fallo es de integridad del estado propio, no un rechazo
/// de un archivo ajeno: quien la restaura deja el único evento.
pub fn verify_stored(envelope: &Value, key: &Value) -> Result<VerifiedDelivery, Error> {
    verify(envelope, key, Origin::Stored)
}

/// Comprueba una entrega inicial, venga de fuera o del propio almacén.
pub(crate) fn verify_initial_from(bytes: &[u8], origin: Origin) -> Result<VerifiedDelivery, Error> {
    let envelope =
        read_document(Document::Envelope, bytes).map_err(|e| origin.rejected("envelope", e))?;
    match envelope["kind"].as_str().and_then(DeliveryKind::from_name) {
        Some(DeliveryKind::Initial) => {
            let mut verified = verify(&envelope, &envelope["key"], origin)?;
            verified.envelope = bytes.to_vec();
            Ok(verified)
        }
        Some(DeliveryKind::Grant) => Err(origin.rejected("kind", Error::UnknownReceipt)),
        None => Err(origin.rejected("kind", Error::Format)),
    }
}

pub(crate) fn verify(
    envelope: &Value,
    key: &Value,
    origin: Origin,
) -> Result<VerifiedDelivery, Error> {
    let started = crate::metrics::start();
    let outer = verify_outer_delivery(envelope, key, origin)?;
    let receipt = verify_receipt(&outer.payload, outer.verifier.for_receipt())?;
    let count = receipt_count(&receipt.payload, origin)?;
    let lines = disclosed_lines(&receipt.claims, count, origin)?;
    check_declared_slots(&outer.payload, &lines, receipt.disclosures, origin)?;
    let verified = VerifiedDelivery {
        envelope: serde_json::to_vec(envelope)
            .map_err(|_| origin.rejected("envelope", Error::Format))?,
        kind: outer.payload["kind"]
            .as_str()
            .and_then(DeliveryKind::from_name)
            .ok_or_else(|| origin.rejected("kind", Error::Profile))?,
        receipt_id: receipt.id,
        receipt: receipt.compact,
        key: key.clone(),
        n: count,
        outer: outer.compact.into(),
        request_id: outer
            .payload
            .get("requestId")
            .and_then(Value::as_str)
            .map(str::to_owned),
        lines,
        version: if receipt.payload["v"] == PADDED_FORMAT_VERSION {
            PADDED_FORMAT_VERSION
        } else {
            FIRST_FORMAT_VERSION
        },
    };
    tracing::debug!(
        target: LOG_TARGET,
        event_name = "signature.verified",
        kind = verified.kind.name(),
        entries = verified.n,
        positions = verified.lines.len(),
        bytes = verified.outer.len(),
        duration_ms = started.elapsed_ms(),
        "Firmas y selección comprobadas"
    );
    Ok(verified)
}

/// Entrega exterior con la firma comprobada contra la clave del expediente.
struct OuterDelivery<'a> {
    compact: &'a str,
    payload: Value,
    verifier: JoseVerifier,
}

/// Comprueba la firma de la entrega y que declara lo mismo que su sobre.
fn verify_outer_delivery<'a>(
    envelope: &'a Value,
    key: &Value,
    origin: Origin,
) -> Result<OuterDelivery<'a>, Error> {
    let verifier = JoseVerifier {
        key: decoding_key(key, origin)?,
        part: SignedPart::Delivery,
        origin,
    };
    let compact = envelope["delivery"]
        .as_str()
        .ok_or_else(|| origin.rejected("envelope", Error::Format))?;
    let payload = verifier.check(compact)?;
    // Sobre, entrega y recibo declaran la misma versión de formato.
    if payload["v"] != envelope["v"] {
        return Err(origin.rejected("version", Error::Version));
    }
    if payload["kind"] != envelope["kind"] {
        return Err(origin.rejected("kind", Error::Profile));
    }
    Ok(OuterDelivery {
        compact,
        payload,
        verifier,
    })
}

fn decoding_key(key: &Value, origin: Origin) -> Result<DecodingKey, Error> {
    DecodingKey::from_ec_components(
        key["x"]
            .as_str()
            .ok_or_else(|| origin.rejected("key", Error::Profile))?,
        key["y"]
            .as_str()
            .ok_or_else(|| origin.rejected("key", Error::Profile))?,
    )
    .map_err(|_| origin.rejected("key", Error::Profile))
}

/// Recibo firmado que viaja dentro de la presentación de una entrega.
struct SignedReceipt {
    /// JWS compacto del recibo, sin revelaciones.
    compact: String,
    id: String,
    payload: Value,
    /// Contenido del recibo con las revelaciones ya resueltas.
    claims: Value,
    /// Revelaciones que acompañan al recibo en esta entrega.
    disclosures: usize,
}

/// Comprueba la presentación de la entrega: identificador, firma del recibo,
/// versión, revelaciones y ausencia de vínculo de clave.
fn verify_receipt(delivery: &Value, verifier: JoseVerifier) -> Result<SignedReceipt, Error> {
    let origin = verifier.origin;
    let presentation = delivery["presentation"]
        .as_str()
        .ok_or_else(|| origin.rejected("presentation", Error::Profile))?;
    let sd_jwt = SdJwt::parse(presentation, &Sha256Hasher)
        .map_err(|_| origin.rejected("presentation", Error::Profile))?;
    let id = Sha256Hasher.hash_b64(sd_jwt.jws.as_bytes());
    if delivery["receiptId"] != id {
        return Err(origin.rejected("receipt_id", Error::ReceiptConflict));
    }
    let payload = verifier.check(&sd_jwt.jws)?;
    if payload["v"] != delivery["v"] {
        return Err(origin.rejected("version", Error::Version));
    }
    let claims = verifier::verify(
        &sd_jwt,
        &verifier,
        &Sha256Hasher,
        &VerificationOptions::default(),
    )
    .map_err(|_| origin.rejected("sd_jwt", Error::Profile))?
    .claims;
    if sd_jwt.kb_jwt.is_some() {
        return Err(origin.rejected("key_binding", Error::Profile));
    }
    Ok(SignedReceipt {
        disclosures: sd_jwt.disclosures.len(),
        compact: sd_jwt.jws,
        id,
        payload,
        claims,
    })
}

/// Número de posiciones del recibo. El esquema ya lo acota.
fn receipt_count(receipt: &Value, origin: Origin) -> Result<u16, Error> {
    receipt["n"]
        .as_u64()
        .and_then(|count| u16::try_from(count).ok())
        .ok_or_else(|| origin.rejected("receipt_count", Error::Profile))
}

/// Líneas que esta entrega revela, por posición. Una posición sin revelar
/// llega como objeto vacío; una revelada, con un único miembro.
fn disclosed_lines(
    claims: &Value,
    count: u16,
    origin: Origin,
) -> Result<BTreeMap<u16, RevealedLine>, Error> {
    let undisclosed = || origin.rejected("disclosures", Error::Profile);
    let mut lines = BTreeMap::new();
    for position in 1..=count {
        let name = format!("m{position:03}");
        let slot = claims
            .get(&name)
            .and_then(Value::as_object)
            .ok_or_else(undisclosed)?;
        if slot.is_empty() {
            continue;
        }
        if slot.len() != 1 {
            return Err(undisclosed());
        }
        let line = slot.get(&name).ok_or_else(undisclosed)?;
        lines.insert(
            position,
            RevealedLine {
                alias: line["alias"].as_str().ok_or_else(undisclosed)?.into(),
                text: line["text"].as_str().ok_or_else(undisclosed)?.into(),
            },
        );
    }
    Ok(lines)
}

/// La entrega declara exactamente las posiciones que revela, y no lleva
/// revelaciones de más.
fn check_declared_slots(
    delivery: &Value,
    lines: &BTreeMap<u16, RevealedLine>,
    disclosures: usize,
    origin: Origin,
) -> Result<(), Error> {
    let declared: Vec<u16> = delivery["slots"]
        .as_array()
        .ok_or_else(|| origin.rejected("slots", Error::Profile))?
        .iter()
        .map(|slot| {
            slot.as_u64()
                .and_then(|slot| u16::try_from(slot).ok())
                .ok_or_else(|| origin.rejected("slots", Error::Profile))
        })
        .collect::<Result<_, _>>()?;
    if lines.keys().copied().collect::<Vec<_>>() != declared || disclosures != lines.len() {
        return Err(origin.rejected("slots", Error::Profile));
    }
    Ok(())
}

/// Qué JWS comprueba un [`JoseVerifier`].
#[derive(Clone, Copy)]
enum SignedPart {
    Delivery,
    Receipt,
}
impl SignedPart {
    fn document(self) -> Document {
        match self {
            Self::Delivery => Document::Delivery,
            Self::Receipt => Document::Receipt,
        }
    }
    /// Valor exigido en la cabecera `typ`.
    fn typ(self) -> &'static str {
        match self {
            Self::Delivery => "sealedlines-delivery+jwt",
            Self::Receipt => "sealedlines+sd-jwt",
        }
    }
    /// Nombre del paso en `signature.rejected`.
    fn step(self) -> &'static str {
        match self {
            Self::Delivery => "outer_jws",
            Self::Receipt => "receipt_jws",
        }
    }
}

struct JoseVerifier {
    key: DecodingKey,
    part: SignedPart,
    /// Viaja con el verificador porque la biblioteca de SD-JWT también lo usa.
    origin: Origin,
}
impl JoseVerifier {
    /// El recibo se comprueba con la misma clave que la entrega exterior.
    fn for_receipt(self) -> Self {
        Self {
            key: self.key,
            part: SignedPart::Receipt,
            origin: self.origin,
        }
    }
    fn check(&self, compact: &str) -> Result<Value, Error> {
        let (header, bytes) = read_compact(compact).map_err(|e| self.rejected("compact", e))?;
        if header["typ"] != self.part.typ() {
            return Err(self.rejected("typ", Error::Profile));
        }
        let payload =
            read_document(self.part.document(), &bytes).map_err(|e| self.rejected("payload", e))?;
        jsonwebtoken::decode::<Value>(compact, &self.key, &signature_policy())
            .map_err(|error| self.signature_rejected(error.kind()))?;
        Ok(payload)
    }
    fn rejected(&self, reason: &'static str, error: Error) -> Error {
        if self.origin == Origin::Stored {
            tracing::debug!(
                target: LOG_TARGET,
                event_name = "signature.rejected",
                error_code = error.code(),
                step = self.part.step(),
                reason,
                "Estado guardado rechazado en la verificación"
            );
        } else {
            tracing::warn!(
                target: LOG_TARGET,
                event_name = "signature.rejected",
                error_code = error.code(),
                step = self.part.step(),
                reason,
                "Entrega rechazada en la verificación"
            );
        }
        error
    }
    fn signature_rejected(&self, kind: &ErrorKind) -> Error {
        // Varias variantes llevan texto ajeno: solo sale un nombre fijo.
        let error_type = match kind {
            ErrorKind::InvalidSignature => "invalid_signature",
            ErrorKind::InvalidToken => "invalid_token",
            ErrorKind::InvalidAlgorithm => "invalid_algorithm",
            ErrorKind::InvalidEcdsaKey | ErrorKind::InvalidKeyFormat => "invalid_key",
            _ => "other",
        };
        if self.origin == Origin::Stored {
            tracing::debug!(
                target: LOG_TARGET,
                event_name = "signature.rejected",
                error_code = Error::Signature.code(),
                step = self.part.step(),
                reason = "signature",
                error_type,
                "Estado guardado rechazado en la verificación"
            );
        } else {
            tracing::warn!(
                target: LOG_TARGET,
                event_name = "signature.rejected",
                error_code = Error::Signature.code(),
                step = self.part.step(),
                reason = "signature",
                error_type,
                "Entrega rechazada en la verificación"
            );
        }
        Error::Signature
    }
}
impl JwtVerifier for JoseVerifier {
    fn verify_jwt(&self, jws: &str) -> Result<Value, SdJwtError> {
        self.check(jws)
            .map_err(|_| SdJwtError::Verification("No se pudo comprobar el recibo".into()))
    }
}

/// Solo la firma ES256: el perfil no usa caducidad, audiencia ni otras
/// declaraciones registradas.
fn signature_policy() -> Validation {
    let mut policy = Validation::new(Algorithm::ES256);
    policy.required_spec_claims.clear();
    policy.validate_exp = false;
    policy.validate_aud = false;
    policy
}

impl Origin {
    /// Deja constancia de qué comprobación de una entrega falló y devuelve el
    /// mismo error. Solo nombres fijos: ni identificadores ni contenido.
    fn rejected(self, step: &'static str, error: Error) -> Error {
        if self == Self::Stored {
            tracing::debug!(
                target: LOG_TARGET,
                event_name = "signature.rejected",
                error_code = error.code(),
                step,
                "Estado guardado rechazado en la verificación"
            );
        } else {
            tracing::warn!(
                target: LOG_TARGET,
                event_name = "signature.rejected",
                error_code = error.code(),
                step,
                "Entrega rechazada en la verificación"
            );
        }
        error
    }
}
