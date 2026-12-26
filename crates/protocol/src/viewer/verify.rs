//! Verificación de una entrega: firma exterior, recibo SD-JWT y selección
//! revelada.
//!
//! El orden de las comprobaciones es parte del contrato: decide qué error
//! recibe quien llama y qué `step` y `reason` lleva `signature.rejected`.
use super::{
    LOG_TARGET, Origin, RevealedLine, VerifiedDelivery, VerifiedInitial,
    origin::{Evidence, Rejected},
};
use crate::{
    Envelope, Error,
    document::{
        Delivery, Document, PublicKey, ReceiptShape, Sealed, Signed, read_compact, read_delivery,
        read_document, read_receipt,
    },
    format::{self, DELIVERY_TYPE, RECEIPT_TYPE},
};
use affinidi_sd_jwt::{
    Disclosure, JwtVerifier, SdHasher, SdJwt, SdJwtError, Sha256Hasher, VerificationOptions,
    verifier,
};
use jsonwebtoken::{Algorithm, DecodingKey, Validation, errors::ErrorKind};
use serde_json::Value;
use std::collections::BTreeMap;

/// Comprueba una entrega inicial que llega de fuera.
pub fn verify_initial(bytes: &[u8]) -> Result<VerifiedInitial, Error> {
    verify_initial_from(bytes, Origin::External)
}

/// Comprueba una entrega inicial, venga de fuera o del propio almacén.
pub(crate) fn verify_initial_from(bytes: &[u8], origin: Origin) -> Result<VerifiedInitial, Error> {
    let envelope = Envelope::read(bytes).map_err(|e| origin.rejected("envelope", e))?;
    match envelope.sealed() {
        Sealed::Initial(signed, key) => Ok(VerifiedInitial {
            delivery: verify(signed, key, origin)?,
            envelope: bytes.to_vec(),
        }),
        Sealed::Grant(_) => Err(origin.rejected("kind", Error::UnknownReceipt)),
        Sealed::Request(_) => Err(origin.rejected("kind", Error::Format)),
    }
}

/// Comprueba la entrega de un sobre contra una clave pública: firma
/// exterior, recibo, revelaciones y selección declarada.
///
/// `signed` trae la clase de entrega y la versión que declara el sobre: la
/// entrega firmada debe declarar las mismas, así que lo verificado es de esa
/// clase por construcción y nadie lo vuelve a mirar.
pub(crate) fn verify(
    signed: Signed<'_>,
    key: &PublicKey,
    origin: Origin,
) -> Result<VerifiedDelivery, Error> {
    let verifier = JoseVerifier {
        key: DecodingKey::from_ec_der(&key.sec1()),
        part: SignedPart::Delivery,
        origin,
    };
    let delivery = verifier.check(signed.compact, read_delivery)?;
    // Sobre, entrega y recibo declaran la misma versión de formato.
    if delivery.version != signed.version {
        return Err(origin.rejected("version", Error::Version));
    }
    if delivery.kind != signed.kind {
        return Err(origin.rejected("kind", Error::Profile));
    }
    let receipt = verify_receipt(&delivery, verifier.for_receipt())?;
    let lines = revealed_lines(&receipt, origin)?;
    // La entrega declara exactamente las posiciones que revela.
    if !lines.keys().eq(&delivery.slots) {
        return Err(origin.rejected("slots", Error::Profile));
    }
    let verified = VerifiedDelivery {
        receipt_id: receipt.id,
        key: key.clone(),
        total: receipt.shape.total,
        outer: signed.compact.into(),
        request_id: delivery.request_id,
        lines,
    };
    tracing::debug!(
        target: LOG_TARGET,
        event_name = "signature.verified",
        kind = signed.kind.operation().as_str(),
        entries = verified.total,
        positions = verified.lines.len(),
        bytes = verified.outer.len(),
        "Firmas y selección comprobadas"
    );
    Ok(verified)
}

/// Recibo firmado que viaja dentro de la presentación de una entrega.
struct SignedReceipt {
    /// Identificador del recibo: resumen de su JWS.
    id: String,
    /// Lo que el recibo declara.
    shape: ReceiptShape,
    /// Contenido del recibo con las revelaciones ya resueltas.
    claims: Value,
    /// Revelaciones que acompañan al recibo en esta entrega.
    disclosures: Vec<Disclosure>,
}

/// Comprueba la presentación de la entrega: identificador, firma del recibo,
/// versión y revelaciones.
fn verify_receipt(delivery: &Delivery, verifier: JoseVerifier) -> Result<SignedReceipt, Error> {
    let origin = verifier.origin;
    let compact = format::presentation_receipt(&delivery.presentation);
    let id = Sha256Hasher.hash_b64(compact.as_bytes());
    if delivery.receipt_id != id {
        return Err(origin.rejected("receipt_id", Error::ReceiptConflict));
    }
    let shape = verifier.check(compact, read_receipt)?;
    if shape.version != delivery.version {
        return Err(origin.rejected("version", Error::Version));
    }
    // La entrega ya se leyó con su presentación: lo que la biblioteca
    // rechace aquí es de las revelaciones frente al recibo firmado. El
    // esquema no deja sitio a un vínculo de clave, que el perfil no usa.
    let sd_jwt = SdJwt::parse(&delivery.presentation, &Sha256Hasher);
    let (claims, disclosures) = sd_jwt
        .and_then(|sd_jwt| {
            let options = VerificationOptions::default();
            let resolved = verifier::verify(&sd_jwt, &verifier, &Sha256Hasher, &options)?;
            Ok((resolved.claims, sd_jwt.disclosures))
        })
        .map_err(|_| origin.rejected("sd_jwt", Error::Profile))?;
    Ok(SignedReceipt {
        id,
        shape,
        claims,
        disclosures,
    })
}

/// Líneas que esta entrega revela, por posición. Cada revelación debe haber
/// quedado, en el recibo ya resuelto, en la posición que lleva su nombre: una
/// que ocupe la de otra, o dos con el mismo nombre, no revelan nada.
fn revealed_lines(
    receipt: &SignedReceipt,
    origin: Origin,
) -> Result<BTreeMap<u16, RevealedLine>, Error> {
    let placed = |disclosure: &Disclosure| {
        let name = disclosure.claim_name.as_deref()?;
        let position = format::claim_position(name)?;
        let (alias, text) = receipt.claims.get(name)?.get(name).and_then(format::line)?;
        let line = RevealedLine {
            alias: alias.into(),
            text: text.into(),
        };
        Some((position, line))
    };
    let lines: Option<BTreeMap<_, _>> = receipt.disclosures.iter().map(placed).collect();
    lines
        .filter(|lines| lines.len() == receipt.disclosures.len())
        .ok_or_else(|| origin.rejected("disclosures", Error::Profile))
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
    /// Contenido del JWS, leído con `read`, si su tipo, su estructura y su
    /// firma son válidos.
    fn check<T>(
        &self,
        compact: &str,
        read: impl FnOnce(&[u8]) -> Result<T, Error>,
    ) -> Result<T, Error> {
        // El sobre o la entrega que lo traen ya lo leyeron como JWS compacto:
        // uno que no lo fuera tampoco sería del tipo que toca.
        let typed = read_compact(compact).ok().filter(|(header, _)| {
            header.get(format::TYPE_HEADER).and_then(Value::as_str) == Some(self.part.typ())
        });
        let Some((_, bytes)) = typed else {
            return Err(self.rejected("typ", Error::Profile));
        };
        let payload = read(&bytes).map_err(|e| self.rejected("payload", e))?;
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
        // Varias variantes llevan texto ajeno: solo sale un nombre fijo. De
        // un JWS ya leído, con ES256 en su cabecera, la biblioteca distingue
        // la clave que no es un punto de la curva de la firma que no
        // corresponde; cualquier otro fallo suyo es también una firma que
        // no se ha podido comprobar.
        let error_type = if matches!(kind, ErrorKind::InvalidEcdsaKey) {
            "invalid_key"
        } else {
            "invalid_signature"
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
        // El rechazo ya consta en el registro: a la biblioteca solo le llega
        // su código estable, nunca el texto recibido.
        self.check(jws, |bytes| read_document(Document::Receipt, bytes))
            .map_err(|error| SdJwtError::Verification(error.code().into()))
    }
}

/// Solo la firma ES256. El perfil no usa caducidad, audiencia ni otras
/// declaraciones registradas, y los esquemas de la entrega y del recibo no
/// las admiten: lo único que hay que retirar es la que la biblioteca exige
/// por omisión.
fn signature_policy() -> Validation {
    let mut policy = Validation::new(Algorithm::ES256);
    policy.required_spec_claims.clear();
    policy
}
