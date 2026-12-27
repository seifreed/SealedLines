//! Verificación de una entrega: firma exterior, recibo SD-JWT y selección
//! revelada.
//!
//! El orden de las comprobaciones es parte del contrato: decide qué error
//! recibe quien llama y qué `step` y `reason` lleva `signature.rejected`.
//! Cada pareja de comprobaciones seguidas con rechazos distintos tiene una
//! prueba con los dos fallos a la vez (`viewer/tests/forged.rs`), y la
//! medida de mutación las intercambia una a una (decisión 0044).
use super::{
    LOG_TARGET, Origin, RevealedLine, VerifiedDelivery, VerifiedInitial,
    origin::{Evidence, Rejected},
};
use crate::{
    Envelope, Error,
    document::{
        Delivery, PublicKey, ReceiptShape, Sealed, Signed, read_compact, read_delivery,
        read_receipt_claims,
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

/// Recibo cuya firma ya se comprobó con una clave: sus bytes exactos, lo
/// que declara y su contenido.
struct CheckedReceipt {
    /// Clave con la que se comprobó.
    key: PublicKey,
    /// JWS compacto del recibo, tal como venía.
    compact: String,
    /// Lo que el recibo declara.
    shape: ReceiptShape,
    /// Contenido firmado, contra el que se resuelven las revelaciones.
    claims: Value,
}

/// El recibo que ya se comprobó en lo que va de una restauración.
///
/// Todas las entregas de un expediente llevan el mismo recibo, firmado con
/// la misma clave, y comprobar su firma es lo más caro de verificar una
/// entrega. Que una firma valga depende solo de la clave y de los bytes
/// firmados: con la misma clave y los mismos bytes, byte a byte, la
/// respuesta es la que ya se tiene, y no se calcula otra vez. Un recibo
/// distinto, o el mismo con otra clave, se comprueba entero. Fuera de una
/// restauración no se recuerda nada: cada entrega que llega se verifica con
/// un registro vacío.
#[derive(Default)]
pub(crate) struct Receipts(Option<CheckedReceipt>);

impl Receipts {
    /// El recibo `compact` comprobado con `key`: el que ya consta, si es ese
    /// mismo con esa misma clave, o el que `check` compruebe ahora.
    fn checked(
        &mut self,
        key: &PublicKey,
        compact: &str,
        check: impl FnOnce() -> Result<(ReceiptShape, Value), Error>,
    ) -> Result<&CheckedReceipt, Error> {
        let known = self
            .0
            .take()
            .filter(|known| known.key == *key && known.compact == compact);
        let receipt = match known {
            Some(known) => known,
            None => {
                let (shape, claims) = check()?;
                CheckedReceipt {
                    key: key.clone(),
                    compact: compact.into(),
                    shape,
                    claims,
                }
            }
        };
        Ok(self.0.insert(receipt))
    }
}

/// Comprueba una entrega inicial que llega de fuera, a partir de sus bytes.
pub fn verify_initial(bytes: &[u8]) -> Result<VerifiedInitial, Error> {
    verify_initial_from(bytes, Origin::External, &mut Receipts::default())
}

/// Comprueba la entrega inicial de un sobre que llega de fuera y ya se leyó.
pub fn verify_initial_envelope(envelope: &Envelope) -> Result<VerifiedInitial, Error> {
    verify_initial_in(envelope, Origin::External, &mut Receipts::default())
}

/// Comprueba una entrega inicial, venga de fuera o del propio almacén, a
/// partir de sus bytes. `receipts` es lo ya comprobado en la restauración
/// en curso.
pub(crate) fn verify_initial_from(
    bytes: &[u8],
    origin: Origin,
    receipts: &mut Receipts,
) -> Result<VerifiedInitial, Error> {
    let envelope = Envelope::read(bytes).map_err(|e| origin.rejected("envelope", e))?;
    verify_initial_in(&envelope, origin, receipts)
}

/// Comprueba la entrega inicial de un sobre ya leído.
fn verify_initial_in(
    envelope: &Envelope,
    origin: Origin,
    receipts: &mut Receipts,
) -> Result<VerifiedInitial, Error> {
    match envelope.sealed() {
        Sealed::Initial(signed, key) => Ok(VerifiedInitial {
            delivery: verify(signed, key, origin, receipts)?,
            envelope: envelope.bytes().to_vec(),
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
///
/// `receipts` es lo ya comprobado en la restauración en curso; quien
/// verifica una sola entrega lo trae vacío.
pub(crate) fn verify(
    signed: Signed<'_>,
    key: &PublicKey,
    origin: Origin,
    receipts: &mut Receipts,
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
    let receipt = verify_receipt(&delivery, key, &verifier.for_receipt(), receipts)?;
    let lines = revealed_lines(&receipt, origin)?;
    // La entrega declara exactamente las posiciones que revela.
    if !lines.keys().eq(&delivery.slots) {
        return Err(origin.rejected("slots", Error::Profile));
    }
    let verified = VerifiedDelivery {
        receipt_id: receipt.id,
        key: key.clone(),
        total: receipt.total,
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
    /// Número de posiciones que el recibo declara.
    total: u16,
    /// Contenido del recibo con las revelaciones ya resueltas.
    claims: Value,
    /// Revelaciones que acompañan al recibo en esta entrega.
    disclosures: Vec<Disclosure>,
}

/// Comprueba la presentación de la entrega: identificador, firma del recibo,
/// versión y revelaciones. La firma del recibo se comprueba una vez: la
/// biblioteca resuelve las revelaciones contra ese mismo recibo, y el de una
/// entrega anterior de la misma restauración, si es el mismo, tampoco se
/// comprueba de nuevo ([`Receipts`]).
fn verify_receipt(
    delivery: &Delivery,
    key: &PublicKey,
    verifier: &JoseVerifier,
    receipts: &mut Receipts,
) -> Result<SignedReceipt, Error> {
    let origin = verifier.origin;
    let compact = format::presentation_receipt(&delivery.presentation);
    let id = Sha256Hasher.hash_b64(compact.as_bytes());
    if delivery.receipt_id != id {
        return Err(origin.rejected("receipt_id", Error::ReceiptConflict));
    }
    let receipt = receipts.checked(key, compact, || {
        verifier.check(compact, read_receipt_claims)
    })?;
    if receipt.shape.version != delivery.version {
        return Err(origin.rejected("version", Error::Version));
    }
    // La entrega ya se leyó con su presentación: lo que la biblioteca
    // rechace aquí es de las revelaciones frente al recibo firmado. El
    // esquema no deja sitio a un vínculo de clave, que el perfil no usa.
    let sd_jwt = SdJwt::parse(&delivery.presentation, &Sha256Hasher);
    let (claims, disclosures) = sd_jwt
        .and_then(|sd_jwt| {
            let options = VerificationOptions::default();
            let resolved = verifier::verify(&sd_jwt, receipt, &Sha256Hasher, &options)?;
            Ok((resolved.claims, sd_jwt.disclosures))
        })
        .map_err(|_| origin.rejected("sd_jwt", Error::Profile))?;
    Ok(SignedReceipt {
        id,
        total: receipt.shape.total,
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
    /// De dónde viene lo que se comprueba: decide el nivel de sus rechazos.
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
impl JwtVerifier for CheckedReceipt {
    /// La biblioteca pide el contenido firmado del JWS de la presentación
    /// que resuelve, que es el recibo ya comprobado: se le entrega sin
    /// comprobar la firma otra vez. Cualquier otro JWS no se ha comprobado
    /// y no se da por bueno; a la biblioteca solo le llega un código
    /// estable, nunca el texto recibido.
    fn verify_jwt(&self, jws: &str) -> Result<Value, SdJwtError> {
        if jws != self.compact {
            return Err(SdJwtError::Verification(Error::Signature.code().into()));
        }
        Ok(self.claims.clone())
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
