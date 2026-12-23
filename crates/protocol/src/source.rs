use crate::{Document, Error, VisibleLine, read_document, verify_initial};
use affinidi_sd_jwt::{JwtSigner, SdHasher, SdJwt, SdJwtError, Sha256Hasher, holder, issuer};
use base64::{Engine, prelude::BASE64_URL_SAFE_NO_PAD};
use jsonwebtoken::{Algorithm, EncodingKey, Header};
use p256::{
    SecretKey,
    elliptic_curve::{Generate, sec1::ToSec1Point},
    pkcs8::EncodePrivateKey,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use zeroize::Zeroizing;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Snapshot {
    label: Zeroizing<String>,
    private_der: Zeroizing<Vec<u8>>,
    full: Zeroizing<String>,
    initial: Option<String>,
    grants: BTreeMap<String, String>,
    denied: BTreeSet<u16>,
    request_history: BTreeMap<String, u16>,
    revision: u64,
}
use std::{
    collections::{BTreeMap, BTreeSet},
    time::{Duration, Instant},
};

#[derive(Clone, PartialEq, Eq)]
pub struct FrozenLine {
    pub alias: String,
    pub text: String,
}

/// Consentimiento efímero ligado al expediente y a su revisión.
pub struct SourcePreview {
    receipt_id: String,
    revision: u64,
    expires: Instant,
    slots: Vec<u16>,
    request_id: Option<String>,
    output: Vec<VisibleLine>,
    cumulative: Vec<u16>,
    all_visible: bool,
    previously_denied: bool,
}
impl SourcePreview {
    pub fn output(&self) -> &[VisibleLine] {
        &self.output
    }
    pub fn cumulative(&self) -> &[u16] {
        &self.cumulative
    }
    pub fn all_visible(&self) -> bool {
        self.all_visible
    }
    pub fn previously_denied(&self) -> bool {
        self.previously_denied
    }
}

struct Signer {
    key: EncodingKey,
}
impl JwtSigner for Signer {
    fn algorithm(&self) -> &str {
        "ES256"
    }
    fn sign_jwt(&self, header: &Value, payload: &Value) -> Result<String, SdJwtError> {
        let mut h = Header::new(Algorithm::ES256);
        h.typ = header["typ"].as_str().map(str::to_owned);
        jsonwebtoken::encode(&h, payload, &self.key)
            .map_err(|_| SdJwtError::Verification("No se pudo firmar la entrega".into()))
    }
}

/// Material privado exclusivamente en memoria hasta integrar el almacén cifrado.
pub struct SourceCase {
    label: String,
    lines: Vec<FrozenLine>,
    signer: Signer,
    key: Value,
    full: SdJwt,
    receipt_id: String,
    exposed: BTreeSet<u16>,
    denied: BTreeSet<u16>,
    request_history: BTreeMap<String, u16>,
    initial: Option<Vec<u8>>,
    grants: BTreeMap<String, Vec<u8>>,
    revision: u64,
    /// Versión de formato del recibo: 1 o 2.
    version: u8,
    /// Posiciones de relleno que preceden al tramo real. Siempre 0 en la v1.
    offset: u16,
    /// Posiciones del recibo. En la v1 coincide con el número de mensajes.
    total: u16,
}

/// Entero uniforme en `0..=max` a partir del generador del sistema. Muestreo
/// con rechazo sobre octetos aleatorios: no introduce sesgo. Los seis últimos
/// octetos de un UUIDv4 son aleatorios por completo.
fn uniform(max: u16) -> u16 {
    let range = u32::from(max) + 1;
    let limit = 256 - 256 % range;
    loop {
        for byte in &uuid::Uuid::new_v4().as_bytes()[10..] {
            if u32::from(*byte) < limit {
                return (u32::from(*byte) % range) as u16;
            }
        }
    }
}

impl SourceCase {
    pub(crate) fn private_lines(&self) -> &[FrozenLine] {
        &self.lines
    }
    /// Versión de formato del recibo de este expediente.
    pub fn format_version(&self) -> u8 {
        self.version
    }
    /// Posición del recibo que ocupa el primer mensaje del tramo. En la v1 es 1.
    pub fn first_position(&self) -> u16 {
        self.offset + 1
    }
    /// Número de posiciones del recibo, incluido el relleno de la v2.
    pub fn receipt_positions(&self) -> u16 {
        self.total
    }
    /// Posiciones del recibo que ocupan los mensajes reales, en orden.
    fn real_positions(&self) -> Vec<u16> {
        (self.offset + 1..=self.offset + self.lines.len() as u16).collect()
    }
    /// Mensaje de una posición del recibo; `None` si es relleno o no existe.
    fn line(&self, position: u16) -> Option<&FrozenLine> {
        position
            .checked_sub(self.offset + 1)
            .and_then(|index| self.lines.get(index as usize))
    }
    /// La emisión completa, vista por un visor, coincide con el tramo y deja
    /// privadas todas las posiciones de relleno.
    fn matches_viewer(&self, viewer: &crate::ViewerCase) -> bool {
        let visible = viewer.visible_lines();
        visible.len() == self.total as usize
            && visible.iter().all(|line| match line {
                VisibleLine::Revealed {
                    position,
                    alias,
                    text,
                } => self
                    .line(*position)
                    .is_some_and(|l| l.alias == *alias && l.text == *text),
                VisibleLine::Private { position } => self.line(*position).is_none(),
            })
    }
    pub(crate) fn authorized(&self) -> Vec<u16> {
        self.exposed.iter().copied().collect()
    }
    pub(crate) fn snapshot(&self) -> Result<Zeroizing<Vec<u8>>, Error> {
        if self.initial.is_none() {
            return Err(Error::UnknownReceipt);
        }
        let snapshot = Snapshot {
            label: Zeroizing::new(self.label.clone()),
            private_der: Zeroizing::new(self.signer.key.as_bytes().to_vec()),
            full: Zeroizing::new(self.full.serialize()),
            initial: self
                .initial
                .as_ref()
                .map(|b| String::from_utf8(b.clone()).map_err(|_| Error::Format))
                .transpose()?,
            grants: self
                .grants
                .iter()
                .map(|(id, b)| {
                    String::from_utf8(b.clone())
                        .map(|b| (id.clone(), b))
                        .map_err(|_| Error::Format)
                })
                .collect::<Result<_, _>>()?,
            denied: self.denied.clone(),
            request_history: self.request_history.clone(),
            revision: self.revision,
        };
        let bytes = serde_json::to_vec(&snapshot)
            .map(Zeroizing::new)
            .map_err(|_| Error::Format)?;
        // Contiene la clave privada: solo se registra el tamaño.
        tracing::trace!(
            event_name = "case.snapshot",
            bytes = bytes.len(),
            "Instantánea del expediente preparada"
        );
        Ok(bytes)
    }
    pub(crate) fn restore(bytes: &[u8]) -> Result<Self, Error> {
        use p256::pkcs8::DecodePrivateKey;
        let started = Instant::now();
        let snapshot: Snapshot = serde_json::from_slice(bytes)
            .map_err(|_| restore_failed("snapshot_json", Error::Format))?;
        if snapshot.revision > i64::MAX as u64 {
            return Err(restore_failed("revision", Error::Profile));
        }
        if snapshot.label.trim().is_empty()
            || snapshot.label.chars().count() > 64
            || snapshot.label.chars().any(char::is_control)
        {
            return Err(restore_failed("label", Error::Profile));
        }
        let secret = SecretKey::from_pkcs8_der(&snapshot.private_der)
            .map_err(|_| restore_failed("private_key", Error::Profile))?;
        let public = secret.public_key().to_sec1_point(false);
        let key = json!({"kty":"EC","crv":"P-256",
            "x":BASE64_URL_SAFE_NO_PAD.encode(public.x().ok_or_else(|| restore_failed("public_key", Error::Profile))?),
            "y":BASE64_URL_SAFE_NO_PAD.encode(public.y().ok_or_else(|| restore_failed("public_key", Error::Profile))?)});
        let receipt = snapshot
            .full
            .split('~')
            .next()
            .ok_or_else(|| restore_failed("receipt_compact", Error::Format))?;
        let (_, payload) =
            crate::read_compact(receipt).map_err(|e| restore_failed("receipt_compact", e))?;
        let payload = read_document(Document::Receipt, &payload)
            .map_err(|e| restore_failed("receipt_document", e))?;
        let n = payload["n"]
            .as_u64()
            .ok_or_else(|| restore_failed("receipt_count", Error::Profile))? as u16;
        let version = payload["v"]
            .as_u64()
            .ok_or_else(|| restore_failed("receipt_version", Error::Profile))?
            as u8;
        let receipt_id = Sha256Hasher.hash_b64(receipt.as_bytes());
        let full = SdJwt::parse(&snapshot.full, &Sha256Hasher)
            .map_err(|_| restore_failed("sd_jwt", Error::Profile))?;
        // El tramo real son las posiciones con revelación: todas en la v1 y un
        // bloque contiguo dentro del recibo en la v2.
        let mut all: Vec<u16> = full
            .disclosures
            .iter()
            .filter_map(|d| d.claim_name.as_deref()?.strip_prefix('m')?.parse().ok())
            .collect();
        all.sort_unstable();
        if all.len() != full.disclosures.len()
            || all.first().is_none_or(|first| *first == 0)
            || all.last().is_none_or(|last| *last > n)
            || all.windows(2).any(|pair| pair[0] + 1 != pair[1])
            || (version == 1 && all.len() != n as usize)
        {
            return Err(restore_failed("disclosures", Error::Profile));
        }
        let offset = all[0] - 1;
        let structural =
            serde_json::to_vec(&json!({"v":version,"kind":"initial","receiptId":receipt_id,
            "slots":all,"presentation":snapshot.full.as_str()}))
            .map_err(|_| restore_failed("structure", Error::Format))?;
        read_document(Document::Delivery, &structural)
            .map_err(|e| restore_failed("structure", e))?;
        let mut lines = Vec::new();
        for &position in &all {
            let name = format!("m{position:03}");
            let disclosure = full
                .disclosures
                .iter()
                .find(|d| d.claim_name.as_deref() == Some(&name))
                .ok_or_else(|| restore_failed("disclosures", Error::Profile))?;
            lines.push(FrozenLine {
                alias: disclosure.claim_value["alias"]
                    .as_str()
                    .ok_or_else(|| restore_failed("disclosures", Error::Profile))?
                    .into(),
                text: disclosure.claim_value["text"]
                    .as_str()
                    .ok_or_else(|| restore_failed("disclosures", Error::Profile))?
                    .into(),
            });
        }
        let initial = snapshot
            .initial
            .ok_or_else(|| restore_failed("initial_missing", Error::UnknownReceipt))?
            .into_bytes();
        let first = verify_initial(&initial).map_err(|e| restore_failed("initial_verify", e))?;
        if first.receipt_id() != receipt_id {
            return Err(restore_failed("initial_receipt", Error::ReceiptConflict));
        }
        let mut exposed: BTreeSet<_> = first.positions().into_iter().collect();
        let mut grants = BTreeMap::new();
        for (id, bytes) in snapshot.grants {
            let bytes = bytes.into_bytes();
            let envelope = read_document(Document::Envelope, &bytes)
                .map_err(|e| restore_failed("grant_envelope", e))?;
            if envelope["kind"] != "grant" {
                return Err(restore_failed("grant_kind", Error::Profile));
            }
            let (_, payload) = crate::read_compact(
                envelope["delivery"]
                    .as_str()
                    .ok_or_else(|| restore_failed("grant_envelope", Error::Format))?,
            )
            .map_err(|e| restore_failed("grant_compact", e))?;
            let payload = read_document(Document::Delivery, &payload)
                .map_err(|e| restore_failed("grant_payload", e))?;
            if payload["requestId"] != id {
                return Err(restore_failed("grant_request", Error::RequestMismatch));
            }
            let verified = crate::viewer::verify(&envelope, &key)
                .map_err(|e| restore_failed("grant_verify", e))?;
            if verified.receipt_id() != receipt_id {
                return Err(restore_failed("grant_receipt", Error::ReceiptConflict));
            }
            for position in verified.positions() {
                if snapshot.request_history.get(&id) != Some(&position) {
                    return Err(restore_failed("grant_history", Error::RequestMismatch));
                }
                if !exposed.insert(position) {
                    return Err(restore_failed("grant_duplicate", Error::AlreadyExposed));
                }
            }
            grants.insert(id, bytes);
        }
        if snapshot.denied.iter().any(|p| *p == 0 || *p > n) {
            return Err(restore_failed("denied", Error::Profile));
        }
        for (id, slot) in &snapshot.request_history {
            if *slot > n {
                return Err(restore_failed("history", Error::RequestMismatch));
            }
            let request = serde_json::to_vec(
                &json!({"v":1,"kind":"request","receiptId":receipt_id,"requestId":id,"slot":slot}),
            )
            .map_err(|_| restore_failed("history", Error::Format))?;
            read_document(Document::Envelope, &request)
                .map_err(|e| restore_failed("history", e))?;
        }
        let result = Self {
            label: snapshot.label.to_string(),
            lines,
            signer: Signer {
                key: EncodingKey::from_ec_der(&snapshot.private_der),
            },
            key,
            full,
            receipt_id,
            exposed,
            denied: snapshot.denied,
            request_history: snapshot.request_history,
            initial: Some(initial),
            grants,
            revision: snapshot.revision,
            version,
            offset,
            total: n,
        };
        let check = result
            .build_delivery(&all, None, "self_check")
            .map_err(|(error, _)| restore_failed("self_check_delivery", error))?;
        let verified =
            verify_initial(&check).map_err(|e| restore_failed("self_check_verify", e))?;
        let viewer =
            crate::ViewerCase::open(verified).map_err(|e| restore_failed("self_check_open", e))?;
        if !result.matches_viewer(&viewer) {
            return Err(restore_failed("self_check_compare", Error::Profile));
        }
        tracing::debug!(
            event_name = "case.restored",
            revision = result.revision,
            entries = result.lines.len(),
            positions = result.exposed.len(),
            count = result.grants.len(),
            bytes = bytes.len(),
            duration_ms = crate::elapsed_ms(started),
            "Expediente de emisión restaurado y comprobado de nuevo"
        );
        Ok(result)
    }
    pub(crate) fn revision(&self) -> u64 {
        self.revision
    }
    /// Emite un recibo v1: una posición por mensaje, numeradas desde 1.
    pub fn new(lines: Vec<FrozenLine>, label: String) -> Result<Self, Error> {
        Self::issue(lines, label, 1, None)
    }
    /// Emite un recibo v2: el tramo se rellena con resúmenes señuelo hasta el
    /// menor cubo de [`crate::BUCKETS`] y se coloca en un desplazamiento
    /// aleatorio, de modo que el recibo no revela su tamaño ni dónde empieza.
    /// Las posiciones de la selección y de las peticiones son las del recibo:
    /// consulta [`Self::first_position`].
    pub fn new_v2(lines: Vec<FrozenLine>, label: String) -> Result<Self, Error> {
        Self::issue(lines, label, 2, None)
    }
    /// `fixed_offset` solo lo fijan las pruebas; en uso real es aleatorio.
    fn issue(
        lines: Vec<FrozenLine>,
        label: String,
        version: u8,
        fixed_offset: Option<u16>,
    ) -> Result<Self, Error> {
        if lines.is_empty()
            || lines.len() > 256
            || label.trim().is_empty()
            || label.chars().count() > 64
            || label.chars().any(char::is_control)
        {
            let reason = if lines.is_empty() || lines.len() > 256 {
                "line_count"
            } else {
                "label"
            };
            return Err(issuance_rejected(reason));
        }
        for line in &lines {
            if line.alias.len() != 1
                || !line.alias.as_bytes()[0].is_ascii_uppercase()
                || line.text.is_empty()
                || line.text.len() > 8192
                || line.text.trim().is_empty()
                || line.text.contains(['\0', '\r'])
            {
                return Err(issuance_rejected("line"));
            }
        }
        let started = Instant::now();
        let secret = SecretKey::try_generate().map_err(|_| issuance_failed("key_generation"))?;
        let public = secret.public_key().to_sec1_point(false);
        let key = json!({"kty":"EC","crv":"P-256",
            "x":BASE64_URL_SAFE_NO_PAD.encode(public.x().ok_or_else(|| issuance_failed("public_key"))?),
            "y":BASE64_URL_SAFE_NO_PAD.encode(public.y().ok_or_else(|| issuance_failed("public_key"))?)});
        let der = secret
            .to_pkcs8_der()
            .map_err(|_| issuance_failed("key_encoding"))?;
        let signer = Signer {
            key: EncodingKey::from_ec_der(der.as_bytes()),
        };
        let count = lines.len() as u16;
        let (total, offset) = if version == 2 {
            let total = crate::BUCKETS
                .into_iter()
                .find(|bucket| *bucket >= count)
                .ok_or_else(|| issuance_failed("bucket"))?;
            let offset = match fixed_offset {
                Some(offset) if offset <= total - count => offset,
                Some(_) => return Err(issuance_failed("offset")),
                None => uniform(total - count),
            };
            (total, offset)
        } else {
            (count, 0)
        };
        let mut claims =
            json!({"v":version,"iss":format!("urn:uuid:{}",uuid::Uuid::new_v4()),"n":total});
        let mut frame = json!({});
        for position in 1..=total {
            let name = format!("m{position:03}");
            match position
                .checked_sub(offset + 1)
                .and_then(|index| lines.get(index as usize))
            {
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
        let full = issuer::issue_with_typ(
            &claims,
            &frame,
            &signer,
            &Sha256Hasher,
            None,
            "sealedlines+sd-jwt",
        )
        .map_err(|_| issuance_failed("sd_jwt_issue"))?;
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
        let all = result.real_positions();
        let bytes = result
            .build_delivery(&all, None, "self_check")
            .map_err(|(error, step)| self_check_failed(step, error))?;
        let verified = verify_initial(&bytes).map_err(|e| self_check_failed("verify", e))?;
        let viewer = crate::ViewerCase::open(verified).map_err(|e| self_check_failed("open", e))?;
        if !result.matches_viewer(&viewer) {
            return Err(self_check_failed("compare", Error::Profile));
        }
        tracing::info!(
            event_name = "issuance.created",
            entries = result.lines.len(),
            duration_ms = crate::elapsed_ms(started),
            "Emisión firmada y comprobada"
        );
        Ok(result)
    }
    pub fn receipt_id(&self) -> &str {
        &self.receipt_id
    }
    pub fn recipient_label(&self) -> &str {
        &self.label
    }
    pub fn preview_initial(&self, slots: &[u16]) -> Result<SourcePreview, Error> {
        if self.initial.is_some() {
            return Err(selection_rejected("already_issued", Error::AlreadyExposed));
        }
        self.preview(slots, None)
            .map_err(|e| selection_rejected("slots", e))
    }
    pub fn preview_request(&self, bytes: &[u8]) -> Result<SourcePreview, Error> {
        if self.initial.is_none() {
            return Err(request_rejected("no_initial", Error::UnknownReceipt));
        }
        let request = read_document(Document::Envelope, bytes)
            .map_err(|e| request_rejected("document", e))?;
        if request["kind"] != "request" {
            return Err(request_rejected("kind", Error::Format));
        }
        if request["receiptId"] != self.receipt_id {
            return Err(request_rejected("receipt", Error::ReceiptConflict));
        }
        let position = request["slot"]
            .as_u64()
            .ok_or_else(|| request_rejected("slot", Error::Format))? as u16;
        // Relleno de la v2: no hay mensaje que mostrar ni que conceder. No deja
        // rastro en el expediente ni produce ningún archivo.
        if position <= self.total && self.line(position).is_none() {
            return Err(request_rejected("filler", Error::Filler));
        }
        if self.exposed.contains(&position) {
            return Err(request_rejected("already_exposed", Error::AlreadyExposed));
        }
        let request_id = request["requestId"]
            .as_str()
            .ok_or_else(|| request_rejected("request_id", Error::Format))?;
        if self.grants.contains_key(request_id)
            || self
                .request_history
                .get(request_id)
                .is_some_and(|p| *p != position)
        {
            return Err(request_rejected("history", Error::RequestMismatch));
        }
        self.preview(&[position], Some(request_id.into()))
            .map_err(|e| request_rejected("slot", e))
    }
    fn preview(&self, slots: &[u16], request_id: Option<String>) -> Result<SourcePreview, Error> {
        if slots.is_empty()
            || slots.windows(2).any(|s| s[0] >= s[1])
            || slots.iter().any(|s| self.line(*s).is_none())
        {
            return Err(Error::Profile);
        }
        let cumulative: BTreeSet<_> = self.exposed.iter().chain(slots).copied().collect();
        // Lo que verá el destinatario: todas las posiciones del recibo.
        let output = (1..=self.total)
            .map(|position| match self.line(position) {
                Some(line) if slots.contains(&position) => VisibleLine::Revealed {
                    position,
                    alias: line.alias.clone(),
                    text: line.text.clone(),
                },
                _ => VisibleLine::Private { position },
            })
            .collect();
        Ok(SourcePreview {
            receipt_id: self.receipt_id.clone(),
            revision: self.revision,
            expires: Instant::now() + Duration::from_secs(120),
            slots: slots.into(),
            request_id,
            output,
            all_visible: cumulative.len() == self.lines.len(),
            cumulative: cumulative.into_iter().collect(),
            previously_denied: slots.iter().any(|s| self.denied.contains(s)),
        })
    }
    /// `approve=false` registra únicamente una negativa local y produce cero archivos.
    pub fn decide(
        &mut self,
        preview: SourcePreview,
        approve: bool,
        confirm_all: bool,
    ) -> Result<Option<Vec<u8>>, Error> {
        if preview.receipt_id != self.receipt_id
            || preview.revision != self.revision
            || Instant::now() >= preview.expires
        {
            let reason = if preview.receipt_id != self.receipt_id {
                "receipt"
            } else if preview.revision != self.revision {
                "revision"
            } else {
                "expired"
            };
            tracing::warn!(
                event_name = "consent.stale_preview",
                error_code = Error::StalePreview.code(),
                reason,
                "Vista previa caducada; no se firma nada"
            );
            return Err(Error::StalePreview);
        }
        if !approve {
            if let Some(id) = &preview.request_id {
                self.request_history.insert(id.clone(), preview.slots[0]);
                self.denied.extend(preview.slots);
            }
            self.revision += 1;
            return Ok(None);
        }
        if preview.all_visible && !confirm_all {
            tracing::warn!(
                event_name = "consent.required",
                error_code = Error::ConsentRequired.code(),
                "Falta confirmar que todo el tramo quedará visible; no se firma nada"
            );
            return Err(Error::ConsentRequired);
        }
        let bytes = self.delivery(&preview.slots, preview.request_id.as_deref())?;
        if let Some(id) = &preview.request_id {
            self.request_history.insert(id.clone(), preview.slots[0]);
        }
        self.exposed.extend(preview.slots);
        match preview.request_id {
            Some(id) => {
                self.grants.insert(id, bytes.clone());
            }
            None => self.initial = Some(bytes.clone()),
        }
        self.revision += 1;
        Ok(Some(bytes))
    }
    pub fn retry_export(&self, request_id: Option<&str>) -> Result<Vec<u8>, Error> {
        match request_id {
            Some(id) => self.grants.get(id),
            None => self.initial.as_ref(),
        }
        .cloned()
        .ok_or(Error::RequestMismatch)
    }
    fn delivery(&self, slots: &[u16], request_id: Option<&str>) -> Result<Vec<u8>, Error> {
        self.build_delivery(slots, request_id, "export")
            .map_err(|(error, step)| {
                tracing::error!(
                    event_name = "delivery.self_check_failed",
                    error_code = error.code(),
                    step,
                    "La entrega recién firmada no supera la comprobación propia"
                );
                error
            })
    }
    /// Firma y comprueba una entrega. Devuelve, junto al error, el paso que
    /// falló: quien llama lo registra una sola vez con su contexto.
    fn build_delivery(
        &self,
        slots: &[u16],
        request_id: Option<&str>,
        purpose: &'static str,
    ) -> Result<Vec<u8>, (Error, &'static str)> {
        let started = Instant::now();
        let names: Vec<_> = slots.iter().map(|s| format!("m{s:03}")).collect();
        let names: Vec<_> = names.iter().map(String::as_str).collect();
        let mut disclosures = holder::select_disclosures(&self.full, &names);
        disclosures.sort_by(|a, b| a.claim_name.cmp(&b.claim_name));
        let presentation = holder::present(&self.full, &disclosures, None, &Sha256Hasher)
            .map_err(|_| (Error::Profile, "presentation"))?
            .serialize();
        let kind = if request_id.is_some() {
            "grant"
        } else {
            "initial"
        };
        let mut payload = json!({"v":self.version,"kind":kind,"receiptId":self.receipt_id,"slots":slots,"presentation":presentation});
        if let Some(id) = request_id {
            payload["requestId"] = id.into();
        }
        let delivery = self
            .signer
            .sign_jwt(&json!({"typ":"sealedlines-delivery+jwt"}), &payload)
            .map_err(|_| (Error::Signature, "sign"))?;
        let mut envelope = json!({"v":self.version,"kind":kind,"delivery":delivery});
        if request_id.is_none() {
            envelope["key"] = self.key.clone();
        }
        let bytes = serde_json::to_vec(&envelope).map_err(|_| (Error::Format, "encode"))?;
        read_document(Document::Envelope, &bytes).map_err(|e| (e, "envelope"))?;
        let verified = crate::viewer::verify(&envelope, &self.key).map_err(|e| (e, "verify"))?;
        if verified.positions() != slots || verified.receipt_id() != self.receipt_id {
            return Err((Error::Profile, "selection"));
        }
        // `positions` es el número de posiciones reveladas, nunca cuáles.
        tracing::debug!(
            event_name = "delivery.signed",
            kind,
            purpose,
            positions = slots.len(),
            bytes = bytes.len(),
            duration_ms = crate::elapsed_ms(started),
            "Entrega firmada y comprobada"
        );
        Ok(bytes)
    }
}

/// Datos de entrada que no pueden emitirse.
fn issuance_rejected(reason: &'static str) -> Error {
    tracing::warn!(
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
        event_name = "issuance.self_check_failed",
        error_code = error.code(),
        step,
        "La emisión recién firmada no supera la comprobación propia"
    );
    error
}

fn selection_rejected(reason: &'static str, error: Error) -> Error {
    tracing::warn!(
        event_name = "selection.rejected",
        error_code = error.code(),
        reason,
        "Selección inicial rechazada"
    );
    error
}

fn request_rejected(reason: &'static str, error: Error) -> Error {
    tracing::warn!(
        event_name = "request.rejected",
        error_code = error.code(),
        reason,
        "Petición de contexto rechazada"
    );
    error
}

/// El estado guardado no supera de nuevo la verificación: señal de integridad.
fn restore_failed(step: &'static str, error: Error) -> Error {
    tracing::error!(
        event_name = "case.restore_failed",
        error_code = error.code(),
        step,
        "El expediente de emisión guardado no supera la comprobación"
    );
    error
}

#[cfg(test)]
mod tests;
