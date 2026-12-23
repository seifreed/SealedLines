use crate::{Document, Error, read_compact, read_document};
use affinidi_sd_jwt::{
    JwtVerifier, SdHasher, SdJwt, SdJwtError, Sha256Hasher, VerificationOptions, verifier,
};
use jsonwebtoken::{Algorithm, DecodingKey, Validation};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, HashMap};
use zeroize::Zeroizing;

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
}
impl VerifiedDelivery {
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
}
impl ViewerCase {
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
        let snapshot: Snapshot = serde_json::from_slice(bytes).map_err(|_| Error::Format)?;
        let mut result = Self::open(verify_initial(snapshot.initial.as_bytes())?)?;
        for (slot, bytes, active) in snapshot.requests {
            let request = read_document(Document::Envelope, bytes.as_bytes())?;
            if request["kind"] != "request"
                || request["receiptId"] != result.receipt_id
                || request["slot"].as_u64() != Some(slot as u64)
                || slot == 0
                || slot > result.n
                || result.lines.contains_key(&slot)
                || result.requests.contains_key(&slot)
            {
                return Err(Error::RequestMismatch);
            }
            let id = request["requestId"]
                .as_str()
                .ok_or(Error::Format)?
                .to_owned();
            if result.pending.insert(id.clone(), slot).is_some() {
                return Err(Error::RequestMismatch);
            }
            result
                .requests
                .insert(slot, (id, bytes.into_bytes(), active));
        }
        for delivery in snapshot.deliveries {
            if result.incorporate(delivery.as_bytes())? != ImportResult::Applied {
                return Err(Error::Profile);
            }
        }
        for (id, _, active) in result.requests.values() {
            if !active {
                result.pending.remove(id);
            }
        }
        if snapshot.revision > i64::MAX as u64 {
            return Err(Error::Profile);
        }
        result.revision = snapshot.revision;
        result.comparison = match snapshot.comparison {
            0 => Comparison::Pending,
            1 => Comparison::Matched,
            2 => Comparison::Mismatch,
            _ => return Err(Error::Profile),
        };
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
        let envelope = read_document(Document::Envelope, bytes)?;
        let kind = envelope["kind"].as_str().ok_or(Error::Format)?;
        let verified = match kind {
            "initial" => verify_initial(bytes)?,
            "grant" => verify(&envelope, &self.key)?,
            _ => return Err(Error::Format),
        };
        if verified.receipt_id != self.receipt_id || verified.receipt != self.receipt {
            return Err(Error::ReceiptConflict);
        }
        if self.applied.contains_key(&verified.outer) {
            return Ok(ImportResult::AlreadyApplied);
        }
        if kind == "initial" || verified.key != self.key {
            return Err(Error::ReceiptConflict);
        }
        if self.comparison == Comparison::Mismatch {
            return Err(Error::CompareMismatch);
        }
        let request_id = verified.request_id.ok_or(Error::RequestMismatch)?;
        let position = *verified.lines.keys().next().ok_or(Error::Profile)?;
        if self.pending.get(&request_id) != Some(&position) || self.lines.contains_key(&position) {
            return Err(Error::RequestMismatch);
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

pub fn verify_initial(bytes: &[u8]) -> Result<VerifiedDelivery, Error> {
    let envelope = read_document(Document::Envelope, bytes)?;
    match envelope["kind"].as_str() {
        Some("initial") => {
            let mut verified = verify(&envelope, &envelope["key"])?;
            verified.envelope = bytes.to_vec();
            Ok(verified)
        }
        Some("grant") => Err(Error::UnknownReceipt),
        _ => Err(Error::Format),
    }
}

struct JoseVerifier {
    key: DecodingKey,
    document: Document,
    typ: &'static str,
}
impl JoseVerifier {
    fn check(&self, compact: &str) -> Result<Value, Error> {
        let (header, bytes) = read_compact(compact)?;
        if header["typ"] != self.typ {
            return Err(Error::Profile);
        }
        let payload = read_document(self.document, &bytes)?;
        let mut policy = Validation::new(Algorithm::ES256);
        policy.required_spec_claims.clear();
        policy.validate_exp = false;
        policy.validate_aud = false;
        jsonwebtoken::decode::<Value>(compact, &self.key, &policy).map_err(|_| Error::Signature)?;
        Ok(payload)
    }
}
impl JwtVerifier for JoseVerifier {
    fn verify_jwt(&self, jws: &str) -> Result<Value, SdJwtError> {
        self.check(jws)
            .map_err(|_| SdJwtError::Verification("No se pudo comprobar el recibo".into()))
    }
}

pub(crate) fn verify(envelope: &Value, key: &Value) -> Result<VerifiedDelivery, Error> {
    let decoding_key = DecodingKey::from_ec_components(
        key["x"].as_str().ok_or(Error::Profile)?,
        key["y"].as_str().ok_or(Error::Profile)?,
    )
    .map_err(|_| Error::Profile)?;
    let outer = envelope["delivery"].as_str().ok_or(Error::Format)?;
    let jose = JoseVerifier {
        key: decoding_key,
        document: Document::Delivery,
        typ: "sealedlines-delivery+jwt",
    };
    let delivery = jose.check(outer)?;
    if delivery["kind"] != envelope["kind"] {
        return Err(Error::Profile);
    }
    let presentation = delivery["presentation"].as_str().ok_or(Error::Profile)?;
    let sd = SdJwt::parse(presentation, &Sha256Hasher).map_err(|_| Error::Profile)?;
    let receipt_id = Sha256Hasher.hash_b64(sd.jws.as_bytes());
    if delivery["receiptId"] != receipt_id {
        return Err(Error::ReceiptConflict);
    }
    let jose = JoseVerifier {
        key: jose.key,
        document: Document::Receipt,
        typ: "sealedlines+sd-jwt",
    };
    let receipt = jose.check(&sd.jws)?;
    let resolved = verifier::verify(&sd, &jose, &Sha256Hasher, &VerificationOptions::default())
        .map_err(|_| Error::Profile)?
        .claims;
    if sd.kb_jwt.is_some() {
        return Err(Error::Profile);
    }
    let n = receipt["n"].as_u64().ok_or(Error::Profile)? as u16;
    let mut lines = BTreeMap::new();
    for position in 1..=n {
        let name = format!("m{position:03}");
        let slot = resolved
            .get(&name)
            .and_then(Value::as_object)
            .ok_or(Error::Profile)?;
        if slot.is_empty() {
            continue;
        }
        if slot.len() != 1 {
            return Err(Error::Profile);
        }
        let value = slot.get(&name).ok_or(Error::Profile)?;
        lines.insert(
            position,
            (
                value["alias"].as_str().ok_or(Error::Profile)?.into(),
                value["text"].as_str().ok_or(Error::Profile)?.into(),
            ),
        );
    }
    let slots: Vec<_> = delivery["slots"]
        .as_array()
        .ok_or(Error::Profile)?
        .iter()
        .map(|s| s.as_u64().ok_or(Error::Profile).map(|s| s as u16))
        .collect::<Result<_, _>>()?;
    if lines.keys().copied().collect::<Vec<_>>() != slots || sd.disclosures.len() != lines.len() {
        return Err(Error::Profile);
    }
    Ok(VerifiedDelivery {
        envelope: serde_json::to_vec(envelope).map_err(|_| Error::Format)?,
        kind: delivery["kind"].as_str().ok_or(Error::Profile)?.into(),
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
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    const INITIAL: &[u8] = include_bytes!("../../../examples/interop/01-inicial.slines");
    const GRANT: &[u8] = include_bytes!("../../../examples/interop/03-ampliacion.slines");
    const OTHER: &[u8] = include_bytes!("../../../examples/interop/05-otro-recibo.slines");
    const REQUEST: &[u8] = include_bytes!("../../../examples/interop/02-pedir-contexto.slines");
    fn case() -> ViewerCase {
        ViewerCase::open(verify_initial(INITIAL).unwrap()).unwrap()
    }
    #[test]
    #[ignore = "requiere vectores sintéticos generados por otras plataformas o implementaciones"]
    fn interop_cross_platform() {
        let root = std::path::PathBuf::from(
            std::env::var_os("SEALEDLINES_INTEROP_DIR")
                .expect("Define SEALEDLINES_INTEROP_DIR con los vectores sintéticos"),
        );
        let cases = if root.join("initial.slines").is_file() {
            vec![root]
        } else {
            let cases: Vec<_> = std::fs::read_dir(root)
                .unwrap()
                .map(|e| e.unwrap().path())
                .filter(|p| p.join("initial.slines").is_file())
                .collect();
            assert_eq!(cases.len(), 3, "Se requieren los tres emisores nativos");
            cases
        };
        for directory in cases {
            let initial = std::fs::read(directory.join("initial.slines")).unwrap();
            let request = std::fs::read(directory.join("request.slines")).unwrap();
            let grant = std::fs::read(directory.join("grant.slines")).unwrap();
            let mut case = ViewerCase::open(verify_initial(&initial).unwrap()).unwrap();
            let request = read_document(Document::Envelope, &request).unwrap();
            assert_eq!(request["receiptId"], case.receipt_id);
            assert_eq!(request["slot"], 2);
            case.pending
                .insert(request["requestId"].as_str().unwrap().into(), 2);
            assert_eq!(case.incorporate(&grant), Ok(ImportResult::Applied));
            assert!(matches!(
                case.visible_lines()[0],
                VisibleLine::Private { position: 1 }
            ));
            assert!(matches!(
                case.visible_lines()[1],
                VisibleLine::Revealed { position: 2, .. }
            ));
            assert_eq!(case.incorporate(&grant), Ok(ImportResult::AlreadyApplied));
        }
    }
    #[test]
    fn v02_v05_v10_two_deliveries_exact_slots_and_duplicates() {
        let verified = verify_initial(INITIAL).unwrap();
        assert_eq!(verified.positions(), vec![3]);
        let mut case = ViewerCase::open(verified).unwrap();
        assert_eq!(case.comparison(), Comparison::Pending);
        assert!(matches!(
            case.visible_lines()[0],
            VisibleLine::Private { position: 1 }
        ));
        assert!(matches!(
            case.visible_lines()[1],
            VisibleLine::Private { position: 2 }
        ));
        assert!(
            matches!(&case.visible_lines()[2], VisibleLine::Revealed { alias, text, .. } if alias == "B" && text == "Si haces eso, no vuelvas mañana.")
        );
        let request = read_document(Document::Envelope, REQUEST).unwrap();
        case.pending
            .insert(request["requestId"].as_str().unwrap().into(), 2);
        assert_eq!(case.incorporate(GRANT), Ok(ImportResult::Applied));
        assert!(
            matches!(&case.visible_lines()[1], VisibleLine::Revealed { position: 2, alias, text } if alias == "A" && text == "Voy a denunciar el vertido.")
        );
        assert!(matches!(
            case.visible_lines()[0],
            VisibleLine::Private { .. }
        ));
        assert_eq!(case.incorporate(GRANT), Ok(ImportResult::AlreadyApplied));
        assert_eq!(case.incorporate(INITIAL), Ok(ImportResult::AlreadyApplied));
    }
    #[test]
    fn v04_v06_v07_context_and_comparison_preserve_state() {
        assert!(matches!(verify_initial(GRANT), Err(Error::UnknownReceipt)));
        let mut case = case();
        let before = case.visible_lines();
        assert_eq!(case.incorporate(GRANT), Err(Error::RequestMismatch));
        assert!(case.visible_lines() == before);
        assert_eq!(case.incorporate(OTHER), Err(Error::ReceiptConflict));
        assert!(case.visible_lines() == before);
        assert_eq!(
            case.compare_receipt("otra referencia"),
            Err(Error::CompareMismatch)
        );
        assert_eq!(case.incorporate(GRANT), Err(Error::CompareMismatch));
        case.compare_receipt(&case.receipt_id.clone()).unwrap();
        assert_eq!(case.comparison(), Comparison::Matched);
        let independent = ViewerCase::open(verify_initial(OTHER).unwrap()).unwrap();
        assert_ne!(independent.receipt_id(), case.receipt_id());
    }
    #[test]
    fn v08_modified_delivery_never_changes_previous_state() {
        use base64::{Engine, prelude::BASE64_URL_SAFE_NO_PAD};
        let mut case = case();
        let before = case.visible_lines();
        let mut envelope: Value = serde_json::from_slice(INITIAL).unwrap();
        let (_, payload) = read_compact(envelope["delivery"].as_str().unwrap()).unwrap();
        let mut payload: Value = serde_json::from_slice(&payload).unwrap();
        payload["slots"] = serde_json::json!([2]);
        let parts: Vec<_> = envelope["delivery"].as_str().unwrap().split('.').collect();
        envelope["delivery"] = format!(
            "{}.{}.{}",
            parts[0],
            BASE64_URL_SAFE_NO_PAD.encode(serde_json::to_vec(&payload).unwrap()),
            parts[2]
        )
        .into();
        assert_eq!(
            case.incorporate(&serde_json::to_vec(&envelope).unwrap()),
            Err(Error::Signature)
        );
        assert!(case.visible_lines() == before);
    }
}
