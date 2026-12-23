use crate::{Document, Error, read_compact, read_document};
use affinidi_sd_jwt::{
    JwtVerifier, SdHasher, SdJwt, SdJwtError, Sha256Hasher, VerificationOptions, verifier,
};
use jsonwebtoken::{Algorithm, DecodingKey, Validation, errors::ErrorKind};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    cell::Cell,
    collections::{BTreeMap, HashMap},
    time::Instant,
};
use zeroize::Zeroizing;

thread_local! {
    /// Este hilo está comprobando de nuevo datos que el propio almacén guardó.
    static STORED: Cell<bool> = const { Cell::new(false) };
}

/// Mientras vive, los rechazos de verificación de este hilo bajan a DEBUG: lo
/// que se comprueba es estado propio y quien lo abrió deja el único evento de
/// integridad. Solo cambia el nivel del registro, nunca el resultado. Va por
/// hilo y no por parámetro porque la verificación se comparte con el caso de
/// origen y con la biblioteca de SD-JWT sin cambiar sus firmas.
pub(crate) struct StoredScope(bool);
pub(crate) fn stored_scope() -> StoredScope {
    StoredScope(STORED.replace(true))
}
impl Drop for StoredScope {
    fn drop(&mut self) {
        STORED.set(self.0);
    }
}
fn stored() -> bool {
    STORED.get()
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Snapshot {
    initial: String,
    deliveries: Vec<String>,
    requests: Vec<(u16, String, bool)>,
    comparison: u8,
    revision: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Comparison {
    Pending,
    Matched,
    Mismatch,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImportResult {
    Applied,
    AlreadyApplied,
}

#[derive(Clone, PartialEq, Eq)]
pub enum VisibleLine {
    Private {
        position: u16,
    },
    Revealed {
        position: u16,
        alias: String,
        text: String,
    },
}

/// No ofrece cuerpos: la proyección solo existe después de incorporar la entrega.
pub struct VerifiedDelivery {
    kind: String,
    receipt_id: String,
    receipt: String,
    key: Value,
    n: u16,
    outer: String,
    request_id: Option<String>,
    envelope: Vec<u8>,
    lines: BTreeMap<u16, (String, String)>,
    version: u8,
}
impl VerifiedDelivery {
    /// Versión de formato: en la 2 una posición privada puede ser relleno.
    pub fn format_version(&self) -> u8 {
        self.version
    }
    pub fn receipt_id(&self) -> &str {
        &self.receipt_id
    }
    pub fn positions(&self) -> Vec<u16> {
        self.lines.keys().copied().collect()
    }
}

/// Estado transitorio para el ensayo. No sustituye a un almacén cifrado.
#[derive(Clone)]
pub struct ViewerCase {
    receipt_id: String,
    receipt: String,
    key: Value,
    n: u16,
    initial: String,
    applied: BTreeMap<String, Vec<u8>>,
    pending: HashMap<String, u16>,
    requests: BTreeMap<u16, (String, Vec<u8>, bool)>,
    lines: BTreeMap<u16, (String, String)>,
    comparison: Comparison,
    revision: u64,
    version: u8,
}
impl ViewerCase {
    /// Versión de formato del recibo. En la 2 el número de posiciones es un
    /// cubo fijo y una posición privada puede ser relleno sin mensaje.
    pub fn format_version(&self) -> u8 {
        self.version
    }
    pub(crate) fn request_states(&self) -> Vec<(u16, String)> {
        self.requests
            .iter()
            .map(|(slot, (_, _, active))| {
                (
                    *slot,
                    if self.lines.contains_key(slot) {
                        "satisfecha"
                    } else if *active {
                        "pendiente"
                    } else {
                        "cancelada"
                    }
                    .into(),
                )
            })
            .collect()
    }
    pub(crate) fn snapshot(&self) -> Result<Zeroizing<Vec<u8>>, Error> {
        let initial = self.applied.get(&self.initial).ok_or(Error::Profile)?;
        let snapshot = Snapshot {
            initial: String::from_utf8(initial.clone()).map_err(|_| Error::Format)?,
            deliveries: self
                .applied
                .iter()
                .filter(|(jws, _)| **jws != self.initial)
                .map(|(_, b)| String::from_utf8(b.clone()).map_err(|_| Error::Format))
                .collect::<Result<_, _>>()?,
            requests: self
                .requests
                .iter()
                .map(|(slot, (_, bytes, active))| {
                    String::from_utf8(bytes.clone())
                        .map(|b| (*slot, b, *active))
                        .map_err(|_| Error::Format)
                })
                .collect::<Result<_, _>>()?,
            revision: self.revision,
            comparison: match self.comparison {
                Comparison::Pending => 0,
                Comparison::Matched => 1,
                Comparison::Mismatch => 2,
            },
        };
        serde_json::to_vec(&snapshot)
            .map(Zeroizing::new)
            .map_err(|_| Error::Format)
    }
    pub(crate) fn restore(bytes: &[u8]) -> Result<Self, Error> {
        let started = Instant::now();
        // Estado propio: un fallo es de integridad (`case.restore_failed`), no
        // un rechazo de un archivo ajeno.
        let _stored = stored_scope();
        let snapshot: Snapshot = serde_json::from_slice(bytes)
            .map_err(|_| restore_failed("snapshot_json", Error::Format))?;
        let initial = verify_initial(snapshot.initial.as_bytes())
            .map_err(|e| restore_failed("initial_verify", e))?;
        let mut result = Self::open(initial).map_err(|e| restore_failed("initial_open", e))?;
        for (slot, bytes, active) in snapshot.requests {
            let request = read_document(Document::Envelope, bytes.as_bytes())
                .map_err(|e| restore_failed("request_document", e))?;
            if request["kind"] != "request"
                || request["receiptId"] != result.receipt_id
                || request["slot"].as_u64() != Some(slot as u64)
                || slot == 0
                || slot > result.n
                || result.lines.contains_key(&slot)
                || result.requests.contains_key(&slot)
            {
                return Err(restore_failed("request_binding", Error::RequestMismatch));
            }
            let id = request["requestId"]
                .as_str()
                .ok_or_else(|| restore_failed("request_id", Error::Format))?
                .to_owned();
            if result.pending.insert(id.clone(), slot).is_some() {
                return Err(restore_failed("request_duplicate", Error::RequestMismatch));
            }
            result
                .requests
                .insert(slot, (id, bytes.into_bytes(), active));
        }
        let deliveries = snapshot.deliveries.len();
        for delivery in snapshot.deliveries {
            if result
                .apply(delivery.as_bytes())
                .map_err(|e| restore_failed("delivery", e))?
                != ImportResult::Applied
            {
                return Err(restore_failed("delivery_duplicate", Error::Profile));
            }
        }
        for (id, _, active) in result.requests.values() {
            if !active {
                result.pending.remove(id);
            }
        }
        if snapshot.revision > i64::MAX as u64 {
            return Err(restore_failed("revision", Error::Profile));
        }
        result.revision = snapshot.revision;
        result.comparison = match snapshot.comparison {
            0 => Comparison::Pending,
            1 => Comparison::Matched,
            2 => Comparison::Mismatch,
            _ => return Err(restore_failed("comparison", Error::Profile)),
        };
        tracing::debug!(
            event_name = "case.restored",
            revision = result.revision,
            entries = result.n,
            positions = result.lines.len(),
            pending = result.pending.len(),
            count = deliveries,
            bytes = bytes.len(),
            duration_ms = crate::elapsed_ms(started),
            "Expediente de lectura restaurado y comprobado de nuevo"
        );
        Ok(result)
    }
    pub(crate) fn revision(&self) -> u64 {
        self.revision
    }
    pub fn open(delivery: VerifiedDelivery) -> Result<Self, Error> {
        if delivery.kind != "initial" {
            return Err(Error::UnknownReceipt);
        }
        Ok(Self {
            receipt_id: delivery.receipt_id,
            receipt: delivery.receipt,
            key: delivery.key,
            n: delivery.n,
            initial: delivery.outer.clone(),
            applied: BTreeMap::from([(delivery.outer, delivery.envelope)]),
            pending: HashMap::new(),
            requests: BTreeMap::new(),
            lines: delivery.lines,
            comparison: Comparison::Pending,
            revision: 0,
            version: delivery.version,
        })
    }
    pub fn receipt_id(&self) -> &str {
        &self.receipt_id
    }
    pub fn make_request(&mut self, position: u16) -> Result<Vec<u8>, Error> {
        if self.comparison == Comparison::Mismatch {
            return Err(Error::CompareMismatch);
        }
        if position == 0 || position > self.n {
            return Err(Error::Profile);
        }
        if self.lines.contains_key(&position) {
            return Err(Error::AlreadyExposed);
        }
        if let Some((_, bytes, active)) = self.requests.get(&position) {
            return if *active {
                tracing::debug!(
                    event_name = "request.prepared",
                    result = "reused",
                    bytes = bytes.len(),
                    "Petición de contexto ya existente reutilizada"
                );
                Ok(bytes.clone())
            } else {
                Err(Error::RequestMismatch)
            };
        }
        let id = uuid::Uuid::new_v4().to_string();
        let bytes = serde_json::to_vec(&serde_json::json!({"v":1,"kind":"request",
            "receiptId":self.receipt_id,"requestId":id,"slot":position}))
        .map_err(|_| Error::Format)?;
        read_document(Document::Envelope, &bytes)?;
        self.pending.insert(id.clone(), position);
        self.requests.insert(position, (id, bytes.clone(), true));
        self.revision += 1;
        tracing::debug!(
            event_name = "request.prepared",
            result = "created",
            bytes = bytes.len(),
            "Petición de contexto creada"
        );
        Ok(bytes)
    }
    pub(crate) fn request_bytes(&self, position: u16) -> Result<&[u8], Error> {
        if self.comparison == Comparison::Mismatch {
            return Err(Error::CompareMismatch);
        }
        if self.lines.contains_key(&position) {
            return Err(Error::AlreadyExposed);
        }
        self.requests
            .get(&position)
            .filter(|(_, _, active)| *active)
            .map(|(_, b, _)| b.as_slice())
            .ok_or(Error::RequestMismatch)
    }
    pub fn cancel_request(&mut self, position: u16) -> Result<(), Error> {
        let (id, _, active) = self
            .requests
            .get_mut(&position)
            .ok_or(Error::RequestMismatch)?;
        *active = false;
        self.pending.remove(id);
        self.revision += 1;
        Ok(())
    }
    pub fn reactivate_request(&mut self, position: u16) -> Result<(), Error> {
        if self.comparison == Comparison::Mismatch {
            return Err(Error::CompareMismatch);
        }
        if self.lines.contains_key(&position) {
            return Err(Error::AlreadyExposed);
        }
        let (id, _, active) = self
            .requests
            .get_mut(&position)
            .ok_or(Error::RequestMismatch)?;
        *active = true;
        self.pending.insert(id.clone(), position);
        self.revision += 1;
        Ok(())
    }
    pub fn comparison(&self) -> Comparison {
        self.comparison
    }
    pub fn compare_receipt(&mut self, id: &str) -> Result<(), Error> {
        self.revision += 1;
        self.comparison = if id == self.receipt_id {
            Comparison::Matched
        } else {
            Comparison::Mismatch
        };
        if self.comparison == Comparison::Mismatch {
            return Err(Error::CompareMismatch);
        }
        Ok(())
    }
    pub fn visible_lines(&self) -> Vec<VisibleLine> {
        (1..=self.n)
            .map(|position| match self.lines.get(&position) {
                Some((alias, text)) => VisibleLine::Revealed {
                    position,
                    alias: alias.clone(),
                    text: text.clone(),
                },
                None => VisibleLine::Private { position },
            })
            .collect()
    }
    pub fn incorporate(&mut self, bytes: &[u8]) -> Result<ImportResult, Error> {
        let result = self.apply(bytes)?;
        match result {
            ImportResult::Applied => tracing::info!(
                event_name = "delivery.incorporated",
                result = "applied",
                bytes = bytes.len(),
                revision = self.revision,
                "Entrega incorporada al expediente"
            ),
            ImportResult::AlreadyApplied => tracing::debug!(
                event_name = "delivery.incorporated",
                result = "already_applied",
                bytes = bytes.len(),
                "Entrega ya incorporada; sin cambios"
            ),
        }
        Ok(result)
    }
    /// Mismas comprobaciones y mismo cambio de estado que [`Self::incorporate`],
    /// para un candidato que solo sirve de vista previa y se descarta: nada se
    /// ha guardado, así que no se anuncia una incorporación.
    pub(crate) fn preview_delivery(&mut self, bytes: &[u8]) -> Result<ImportResult, Error> {
        let result = self.apply(bytes)?;
        tracing::debug!(
            event_name = "delivery.previewed",
            result = match result {
                ImportResult::Applied => "applied",
                ImportResult::AlreadyApplied => "already_applied",
            },
            bytes = bytes.len(),
            "Entrega comprobada para la vista previa; nada guardado"
        );
        Ok(result)
    }
    /// Como [`Self::incorporate`], para la aplicación: el expediente aún no
    /// está guardado y la transición la anuncia quien lo guarda.
    pub(crate) fn incorporate_unsaved(&mut self, bytes: &[u8]) -> Result<ImportResult, Error> {
        let result = self.apply(bytes)?;
        tracing::debug!(
            event_name = "delivery.incorporated",
            result = match result {
                ImportResult::Applied => "applied",
                ImportResult::AlreadyApplied => "already_applied",
            },
            bytes = bytes.len(),
            revision = self.revision,
            "Entrega incorporada en memoria; pendiente de guardar"
        );
        Ok(result)
    }
    /// Incorpora sin anunciar el resultado: la restauración repite este paso por
    /// cada entrega guardada. Los rechazos sí se registran aquí, una sola vez; los
    /// de firma ya quedan registrados en la verificación.
    fn apply(&mut self, bytes: &[u8]) -> Result<ImportResult, Error> {
        let envelope = read_document(Document::Envelope, bytes)
            .map_err(|e| delivery_rejected("envelope", e))?;
        let kind = envelope["kind"]
            .as_str()
            .ok_or_else(|| delivery_rejected("kind", Error::Format))?;
        let verified = match kind {
            "initial" => verify_initial(bytes)?,
            "grant" => verify(&envelope, &self.key)?,
            _ => return Err(delivery_rejected("kind", Error::Format)),
        };
        if verified.receipt_id != self.receipt_id || verified.receipt != self.receipt {
            return Err(delivery_rejected("receipt", Error::ReceiptConflict));
        }
        if self.applied.contains_key(&verified.outer) {
            return Ok(ImportResult::AlreadyApplied);
        }
        if kind == "initial" || verified.key != self.key {
            let reason = if kind == "initial" {
                "second_initial"
            } else {
                "key"
            };
            return Err(delivery_rejected(reason, Error::ReceiptConflict));
        }
        if self.comparison == Comparison::Mismatch {
            return Err(delivery_rejected("blocked", Error::CompareMismatch));
        }
        let request_id = verified
            .request_id
            .ok_or_else(|| delivery_rejected("request_id", Error::RequestMismatch))?;
        let position = *verified
            .lines
            .keys()
            .next()
            .ok_or_else(|| delivery_rejected("positions", Error::Profile))?;
        if self.pending.get(&request_id) != Some(&position) || self.lines.contains_key(&position) {
            return Err(delivery_rejected("request", Error::RequestMismatch));
        }
        self.lines.extend(verified.lines);
        self.pending.remove(&request_id);
        self.applied.insert(verified.outer, bytes.to_vec());
        self.revision += 1;
        Ok(ImportResult::Applied)
    }
    pub fn initial_delivery(&self) -> &str {
        &self.initial
    }
}

/// Deja constancia de qué comprobación de una entrega externa falló y devuelve
/// el mismo error. Solo nombres fijos: ni identificadores ni contenido.
fn rejected(step: &'static str, error: Error) -> Error {
    if stored() {
        tracing::debug!(
            event_name = "signature.rejected",
            error_code = error.code(),
            step,
            "Estado guardado rechazado en la verificación"
        );
    } else {
        tracing::warn!(
            event_name = "signature.rejected",
            error_code = error.code(),
            step,
            "Entrega rechazada en la verificación"
        );
    }
    error
}

/// Entrega válida que este expediente no puede aceptar.
fn delivery_rejected(reason: &'static str, error: Error) -> Error {
    if stored() {
        tracing::debug!(
            event_name = "delivery.rejected",
            error_code = error.code(),
            reason,
            "Entrega guardada no incorporada al restaurar"
        );
    } else {
        tracing::warn!(
            event_name = "delivery.rejected",
            error_code = error.code(),
            reason,
            "Entrega no incorporada al expediente"
        );
    }
    error
}

/// El estado guardado no supera de nuevo la verificación: señal de integridad.
fn restore_failed(step: &'static str, error: Error) -> Error {
    tracing::error!(
        event_name = "case.restore_failed",
        error_code = error.code(),
        step,
        "El expediente de lectura guardado no supera la comprobación"
    );
    error
}

pub fn verify_initial(bytes: &[u8]) -> Result<VerifiedDelivery, Error> {
    let envelope = read_document(Document::Envelope, bytes).map_err(|e| rejected("envelope", e))?;
    match envelope["kind"].as_str() {
        Some("initial") => {
            let mut verified = verify(&envelope, &envelope["key"])?;
            verified.envelope = bytes.to_vec();
            Ok(verified)
        }
        Some("grant") => Err(rejected("kind", Error::UnknownReceipt)),
        _ => Err(rejected("kind", Error::Format)),
    }
}

struct JoseVerifier {
    key: DecodingKey,
    document: Document,
    typ: &'static str,
}
impl JoseVerifier {
    fn check(&self, compact: &str) -> Result<Value, Error> {
        let (header, bytes) = read_compact(compact).map_err(|e| self.rejected("compact", e))?;
        if header["typ"] != self.typ {
            return Err(self.rejected("typ", Error::Profile));
        }
        let payload =
            read_document(self.document, &bytes).map_err(|e| self.rejected("payload", e))?;
        let mut policy = Validation::new(Algorithm::ES256);
        policy.required_spec_claims.clear();
        policy.validate_exp = false;
        policy.validate_aud = false;
        jsonwebtoken::decode::<Value>(compact, &self.key, &policy).map_err(|error| {
            // Varias variantes llevan texto ajeno: solo sale un nombre fijo.
            let error_type = match error.kind() {
                ErrorKind::InvalidSignature => "invalid_signature",
                ErrorKind::InvalidToken => "invalid_token",
                ErrorKind::InvalidAlgorithm => "invalid_algorithm",
                ErrorKind::InvalidEcdsaKey | ErrorKind::InvalidKeyFormat => "invalid_key",
                _ => "other",
            };
            if stored() {
                tracing::debug!(
                    event_name = "signature.rejected",
                    error_code = Error::Signature.code(),
                    step = self.step(),
                    reason = "signature",
                    error_type,
                    "Estado guardado rechazado en la verificación"
                );
            } else {
                tracing::warn!(
                    event_name = "signature.rejected",
                    error_code = Error::Signature.code(),
                    step = self.step(),
                    reason = "signature",
                    error_type,
                    "Entrega rechazada en la verificación"
                );
            }
            Error::Signature
        })?;
        Ok(payload)
    }
    /// Qué JWS comprueba este verificador: la entrega exterior o el recibo.
    fn step(&self) -> &'static str {
        match self.document {
            Document::Receipt => "receipt_jws",
            _ => "outer_jws",
        }
    }
    fn rejected(&self, reason: &'static str, error: Error) -> Error {
        if stored() {
            tracing::debug!(
                event_name = "signature.rejected",
                error_code = error.code(),
                step = self.step(),
                reason,
                "Estado guardado rechazado en la verificación"
            );
        } else {
            tracing::warn!(
                event_name = "signature.rejected",
                error_code = error.code(),
                step = self.step(),
                reason,
                "Entrega rechazada en la verificación"
            );
        }
        error
    }
}
impl JwtVerifier for JoseVerifier {
    fn verify_jwt(&self, jws: &str) -> Result<Value, SdJwtError> {
        self.check(jws)
            .map_err(|_| SdJwtError::Verification("No se pudo comprobar el recibo".into()))
    }
}

pub(crate) fn verify(envelope: &Value, key: &Value) -> Result<VerifiedDelivery, Error> {
    let started = Instant::now();
    let decoding_key = DecodingKey::from_ec_components(
        key["x"]
            .as_str()
            .ok_or_else(|| rejected("key", Error::Profile))?,
        key["y"]
            .as_str()
            .ok_or_else(|| rejected("key", Error::Profile))?,
    )
    .map_err(|_| rejected("key", Error::Profile))?;
    let outer = envelope["delivery"]
        .as_str()
        .ok_or_else(|| rejected("envelope", Error::Format))?;
    let jose = JoseVerifier {
        key: decoding_key,
        document: Document::Delivery,
        typ: "sealedlines-delivery+jwt",
    };
    let delivery = jose.check(outer)?;
    // Sobre, entrega y recibo declaran la misma versión de formato.
    if delivery["v"] != envelope["v"] {
        return Err(rejected("version", Error::Version));
    }
    if delivery["kind"] != envelope["kind"] {
        return Err(rejected("kind", Error::Profile));
    }
    let presentation = delivery["presentation"]
        .as_str()
        .ok_or_else(|| rejected("presentation", Error::Profile))?;
    let sd = SdJwt::parse(presentation, &Sha256Hasher)
        .map_err(|_| rejected("presentation", Error::Profile))?;
    let receipt_id = Sha256Hasher.hash_b64(sd.jws.as_bytes());
    if delivery["receiptId"] != receipt_id {
        return Err(rejected("receipt_id", Error::ReceiptConflict));
    }
    let jose = JoseVerifier {
        key: jose.key,
        document: Document::Receipt,
        typ: "sealedlines+sd-jwt",
    };
    let receipt = jose.check(&sd.jws)?;
    if receipt["v"] != delivery["v"] {
        return Err(rejected("version", Error::Version));
    }
    let resolved = verifier::verify(&sd, &jose, &Sha256Hasher, &VerificationOptions::default())
        .map_err(|_| rejected("sd_jwt", Error::Profile))?
        .claims;
    if sd.kb_jwt.is_some() {
        return Err(rejected("key_binding", Error::Profile));
    }
    let n = receipt["n"]
        .as_u64()
        .ok_or_else(|| rejected("receipt_count", Error::Profile))? as u16;
    let mut lines = BTreeMap::new();
    for position in 1..=n {
        let name = format!("m{position:03}");
        let slot = resolved
            .get(&name)
            .and_then(Value::as_object)
            .ok_or_else(|| rejected("disclosures", Error::Profile))?;
        if slot.is_empty() {
            continue;
        }
        if slot.len() != 1 {
            return Err(rejected("disclosures", Error::Profile));
        }
        let value = slot
            .get(&name)
            .ok_or_else(|| rejected("disclosures", Error::Profile))?;
        lines.insert(
            position,
            (
                value["alias"]
                    .as_str()
                    .ok_or_else(|| rejected("disclosures", Error::Profile))?
                    .into(),
                value["text"]
                    .as_str()
                    .ok_or_else(|| rejected("disclosures", Error::Profile))?
                    .into(),
            ),
        );
    }
    let slots: Vec<_> = delivery["slots"]
        .as_array()
        .ok_or_else(|| rejected("slots", Error::Profile))?
        .iter()
        .map(|s| {
            s.as_u64()
                .ok_or_else(|| rejected("slots", Error::Profile))
                .map(|s| s as u16)
        })
        .collect::<Result<_, _>>()?;
    if lines.keys().copied().collect::<Vec<_>>() != slots || sd.disclosures.len() != lines.len() {
        return Err(rejected("slots", Error::Profile));
    }
    let verified = VerifiedDelivery {
        envelope: serde_json::to_vec(envelope).map_err(|_| rejected("envelope", Error::Format))?,
        kind: delivery["kind"]
            .as_str()
            .ok_or_else(|| rejected("kind", Error::Profile))?
            .into(),
        receipt_id,
        receipt: sd.jws,
        key: key.clone(),
        n,
        outer: outer.into(),
        request_id: delivery
            .get("requestId")
            .and_then(Value::as_str)
            .map(str::to_owned),
        lines,
        version: if receipt["v"] == 2 { 2 } else { 1 },
    };
    // `kind` solo puede ser uno de los dos valores que admite el esquema.
    tracing::debug!(
        event_name = "signature.verified",
        kind = if verified.kind == "grant" {
            "grant"
        } else {
            "initial"
        },
        entries = verified.n,
        positions = verified.lines.len(),
        bytes = verified.outer.len(),
        duration_ms = crate::elapsed_ms(started),
        "Firmas y selección comprobadas"
    );
    Ok(verified)
}

#[cfg(test)]
mod tests;
