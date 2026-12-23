//! Verificación de una entrega: firma exterior, recibo SD-JWT y selección
//! revelada.
//!
//! El orden de las comprobaciones es parte del contrato: decide qué error
//! recibe quien llama y qué `step` y `reason` lleva `signature.rejected`.
use super::{
    DeliveryKind, LOG_TARGET, Origin, RevealedLine, VerifiedDelivery,
    origin::{Evidence, Rejected},
};
use crate::{
    Envelope, Error, Operation,
    document::{DeliveryClaims, Document, KEY_X, KEY_Y, read_compact, read_document},
    format::{self, DELIVERY_TYPE, RECEIPT_TYPE},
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

/// Comprueba una entrega inicial, venga de fuera o del propio almacén.
pub(crate) fn verify_initial_from(bytes: &[u8], origin: Origin) -> Result<VerifiedDelivery, Error> {
    let envelope = Envelope::read(bytes).map_err(|e| origin.rejected("envelope", e))?;
    match envelope.kind() {
        Operation::Initial => {
            let key = envelope
                .key()
                .ok_or_else(|| origin.rejected("key", Error::Profile))?;
            let mut verified = verify(&envelope, key, origin)?;
            verified.envelope = bytes.to_vec();
            Ok(verified)
        }
        Operation::Grant => Err(origin.rejected("kind", Error::UnknownReceipt)),
        Operation::Request => Err(origin.rejected("kind", Error::Format)),
    }
}

/// Comprueba la entrega de un sobre contra una clave pública: firma
/// exterior, recibo, revelaciones y selección declarada.
pub(crate) fn verify(
    envelope: &Envelope,
    key: &Value,
    origin: Origin,
) -> Result<VerifiedDelivery, Error> {
    let started = crate::metrics::start();
    let outer = verify_outer_delivery(envelope, key, origin)?;
    let receipt = verify_receipt(&outer.payload, outer.verifier.for_receipt())?;
    let count = receipt_count(&receipt.payload, origin)?;
    let lines = disclosed_lines(&receipt.claims, count, origin)?;
    let claims = DeliveryClaims(&outer.payload);
    check_declared_slots(&claims, &lines, receipt.disclosures, origin)?;
    let verified = VerifiedDelivery {
        envelope: serde_json::to_vec(envelope.value())
            .map_err(|_| origin.rejected("envelope", Error::Format))?,
        kind: claims
            .kind()
            .and_then(DeliveryKind::of)
            .ok_or_else(|| origin.rejected("kind", Error::Profile))?,
        receipt_id: receipt.id,
        receipt: receipt.compact,
        key: key.clone(),
        total: count,
        outer: outer.compact.into(),
        request_id: claims.request_id().map(str::to_owned),
        lines,
    };
    tracing::debug!(
        target: LOG_TARGET,
        event_name = "signature.verified",
        kind = verified.kind.name(),
        entries = verified.total,
        positions = verified.lines.len(),
        bytes = verified.outer.len(),
        duration_ms = started.elapsed_ms(),
        "Firmas y selección comprobadas"
    );
    Ok(verified)
}

/// Versión de formato que declara un recibo ya verificado: la segunda si lo
/// dice, la primera en cualquier otro caso.
#[cfg(feature = "testing")]
pub(super) fn receipt_version(compact: &str) -> u8 {
    use crate::limits::{FIRST_FORMAT_VERSION, PADDED_FORMAT_VERSION};
    let declared = read_compact(compact)
        .ok()
        .and_then(|(_, payload)| serde_json::from_slice::<Value>(&payload).ok())
        .and_then(|receipt| receipt.get(format::VERSION).and_then(format::version));
    if declared == Some(PADDED_FORMAT_VERSION) {
        PADDED_FORMAT_VERSION
    } else {
        FIRST_FORMAT_VERSION
    }
}

/// Entrega exterior con la firma comprobada contra la clave del expediente.
struct OuterDelivery<'a> {
    /// JWS compacto de la entrega.
    compact: &'a str,
    /// Contenido firmado.
    payload: Value,
    /// Verificador con la clave del expediente.
    verifier: JoseVerifier,
}

/// Comprueba la firma de la entrega y que declara lo mismo que su sobre.
fn verify_outer_delivery<'a>(
    envelope: &'a Envelope,
    key: &Value,
    origin: Origin,
) -> Result<OuterDelivery<'a>, Error> {
    let verifier = JoseVerifier {
        key: decoding_key(key, origin)?,
        part: SignedPart::Delivery,
        origin,
    };
    let compact = envelope
        .delivery()
        .ok_or_else(|| origin.rejected("envelope", Error::Format))?;
    let payload = verifier.check(compact)?;
    let claims = DeliveryClaims(&payload);
    // Sobre, entrega y recibo declaran la misma versión de formato.
    if claims.version() != envelope.version() {
        return Err(origin.rejected("version", Error::Version));
    }
    if claims.kind() != Some(envelope.kind()) {
        return Err(origin.rejected("kind", Error::Profile));
    }
    Ok(OuterDelivery {
        compact,
        payload,
        verifier,
    })
}

/// Clave de verificación a partir de las coordenadas de una clave pública JWK.
fn decoding_key(key: &Value, origin: Origin) -> Result<DecodingKey, Error> {
    let coordinate = |name: &str| key.get(name).and_then(Value::as_str);
    let (Some(x), Some(y)) = (coordinate(KEY_X), coordinate(KEY_Y)) else {
        return Err(origin.rejected("key", Error::Profile));
    };
    DecodingKey::from_ec_components(x, y).map_err(|_| origin.rejected("key", Error::Profile))
}

/// Recibo firmado que viaja dentro de la presentación de una entrega.
struct SignedReceipt {
    /// JWS compacto del recibo, sin revelaciones.
    compact: String,
    /// Identificador del recibo: resumen de su JWS.
    id: String,
    /// Contenido firmado del recibo.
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
    let delivery = DeliveryClaims(delivery);
    let presentation = delivery
        .presentation()
        .ok_or_else(|| origin.rejected("presentation", Error::Profile))?;
    let sd_jwt = SdJwt::parse(presentation, &Sha256Hasher)
        .map_err(|_| origin.rejected("presentation", Error::Profile))?;
    let id = Sha256Hasher.hash_b64(sd_jwt.jws.as_bytes());
    if delivery.receipt_id() != Some(id.as_str()) {
        return Err(origin.rejected("receipt_id", Error::ReceiptConflict));
    }
    let payload = verifier.check(&sd_jwt.jws)?;
    if payload.get(format::VERSION) != delivery.version() {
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
    format::receipt_total(receipt).ok_or_else(|| origin.rejected("receipt_count", Error::Profile))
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
        let name = format::claim_name(position);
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
        let (alias, text) = slot
            .get(&name)
            .and_then(format::line)
            .ok_or_else(undisclosed)?;
        lines.insert(
            position,
            RevealedLine {
                alias: alias.into(),
                text: text.into(),
            },
        );
    }
    Ok(lines)
}

/// La entrega declara exactamente las posiciones que revela, y no lleva
/// revelaciones de más.
fn check_declared_slots(
    delivery: &DeliveryClaims<'_>,
    lines: &BTreeMap<u16, RevealedLine>,
    disclosures: usize,
    origin: Origin,
) -> Result<(), Error> {
    let declared = delivery
        .slots()
        .ok_or_else(|| origin.rejected("slots", Error::Profile))?;
    if lines.keys().copied().collect::<Vec<_>>() != declared || disclosures != lines.len() {
        return Err(origin.rejected("slots", Error::Profile));
    }
    Ok(())
}

/// Qué JWS comprueba un [`JoseVerifier`].
#[derive(Clone, Copy)]
enum SignedPart {
    /// La entrega exterior.
    Delivery,
    /// El recibo que viaja en su presentación.
    Receipt,
}
impl SignedPart {
    /// Documento que contiene este JWS.
    fn document(self) -> Document {
        match self {
            Self::Delivery => Document::Delivery,
            Self::Receipt => Document::Receipt,
        }
    }
    /// Valor exigido en la cabecera `typ`.
    fn typ(self) -> &'static str {
        match self {
            Self::Delivery => DELIVERY_TYPE,
            Self::Receipt => RECEIPT_TYPE,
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

/// Comprueba un JWS del formato: tipo, contenido y firma ES256.
struct JoseVerifier {
    /// Clave pública del expediente.
    key: DecodingKey,
    /// Qué JWS se comprueba.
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
    /// Contenido del JWS si su tipo, su estructura y su firma son válidos.
    fn check(&self, compact: &str) -> Result<Value, Error> {
        let (header, bytes) = read_compact(compact).map_err(|e| self.rejected("compact", e))?;
        if header.get(format::TYPE_HEADER).and_then(Value::as_str) != Some(self.part.typ()) {
            return Err(self.rejected("typ", Error::Profile));
        }
        let payload =
            read_document(self.part.document(), &bytes).map_err(|e| self.rejected("payload", e))?;
        jsonwebtoken::decode::<Value>(compact, &self.key, &signature_policy())
            .map_err(|error| self.signature_rejected(error.kind()))?;
        Ok(payload)
    }
    /// Rechazo de una comprobación de este JWS.
    fn rejected(&self, reason: &'static str, error: Error) -> Error {
        let evidence = Evidence {
            step: Some(self.part.step()),
            reason: Some(reason),
            error_type: None,
        };
        self.origin
            .log_rejected(Rejected::Verification, evidence, error)
    }
    /// Rechazo de la firma, con la clase de fallo de la biblioteca.
    fn signature_rejected(&self, kind: &ErrorKind) -> Error {
        // Varias variantes llevan texto ajeno: solo sale un nombre fijo.
        let error_type = match kind {
            ErrorKind::InvalidSignature => "invalid_signature",
            ErrorKind::InvalidToken => "invalid_token",
            ErrorKind::InvalidAlgorithm => "invalid_algorithm",
            ErrorKind::InvalidEcdsaKey | ErrorKind::InvalidKeyFormat => "invalid_key",
            _ => "other",
        };
        let evidence = Evidence {
            step: Some(self.part.step()),
            reason: Some("signature"),
            error_type: Some(error_type),
        };
        self.origin
            .log_rejected(Rejected::Verification, evidence, Error::Signature)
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
