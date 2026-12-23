//! Instantánea del expediente: lo que guarda el almacén cifrado y la
//! verificación completa con la que se recupera.
use super::{LOG_TARGET, Signer, SourceCase, label_is_valid, public_jwk};
use crate::{
    Envelope, Error, FrozenLine, Operation,
    document::{
        DeliveryClaims, Document, delivery_claims, read_compact, read_document, request_envelope,
    },
    format,
    limits::{FIRST_FORMAT_VERSION, REQUEST_FORMAT_VERSION},
    viewer::{Origin, verify, verify_initial_from},
};
use affinidi_sd_jwt::{SdHasher, SdJwt, Sha256Hasher};
use jsonwebtoken::EncodingKey;
use p256::{SecretKey, pkcs8::DecodePrivateKey};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use zeroize::Zeroizing;

/// Lo que se guarda de un expediente de emisión. El resto se deduce al
/// restaurarlo.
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

/// Recibo firmado de una instantánea, ya leído.
struct Receipt {
    /// Posiciones del recibo.
    total: u16,
    /// Versión de formato.
    version: u8,
    /// Identificador del recibo.
    id: String,
    /// Emisión completa: el recibo con todas sus revelaciones.
    full: SdJwt,
}

/// Lo que debe cumplir cada ampliación guardada.
struct GrantCheck<'a> {
    /// Clave pública del expediente.
    key: &'a Value,
    /// Recibo del expediente.
    receipt_id: &'a str,
    /// Posición que pidió cada petición.
    history: &'a BTreeMap<String, u16>,
}

impl SourceCase {
    /// Estado completo del expediente para guardarlo cifrado. Contiene la
    /// clave privada de emisión: no debe salir del almacén.
    pub fn snapshot(&self) -> Result<Zeroizing<Vec<u8>>, Error> {
        let initial = self.initial.as_ref().ok_or(Error::UnknownReceipt)?;
        let snapshot = Snapshot {
            label: Zeroizing::new(self.label.clone()),
            private_der: Zeroizing::new(self.signer.key.as_bytes().to_vec()),
            full: Zeroizing::new(self.full.serialize()),
            initial: Some(stored_text(initial)?),
            grants: self
                .grants
                .iter()
                .map(|(id, bytes)| stored_text(bytes).map(|text| (id.clone(), text)))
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
            target: LOG_TARGET,
            event_name = "case.snapshot",
            bytes = bytes.len(),
            "Instantánea del expediente preparada"
        );
        Ok(bytes)
    }
    /// Recupera un expediente guardado repitiendo toda la verificación: nada
    /// de la instantánea se da por bueno.
    pub fn restore(bytes: &[u8]) -> Result<Self, Error> {
        let started = crate::metrics::start();
        let snapshot = read_snapshot(bytes)?;
        let key = restore_key(&snapshot.private_der)?;
        let receipt = read_receipt(&snapshot.full)?;
        let positions = real_positions(&receipt)?;
        check_structure(&receipt, &positions, &snapshot.full)?;
        let lines = restore_lines(&receipt.full, &positions)?;
        let (initial, mut exposed) = restore_initial(snapshot.initial, &receipt.id)?;
        let offset = positions
            .first()
            .and_then(|first| first.checked_sub(1))
            .ok_or_else(|| restore_failed("disclosures", Error::Profile))?;
        let check = GrantCheck {
            key: &key,
            receipt_id: &receipt.id,
            history: &snapshot.request_history,
        };
        let grants = restore_grants(snapshot.grants, &check, &mut exposed)?;
        check_denied(&snapshot.denied, receipt.total)?;
        check_history(&snapshot.request_history, &receipt)?;
        let result = Self {
            label: snapshot.label.to_string(),
            lines,
            signer: Signer {
                key: EncodingKey::from_ec_der(&snapshot.private_der),
            },
            key,
            full: receipt.full,
            receipt_id: receipt.id,
            exposed,
            denied: snapshot.denied,
            request_history: snapshot.request_history,
            initial: Some(initial),
            grants,
            revision: snapshot.revision,
            version: receipt.version,
            offset,
            total: receipt.total,
        };
        result
            .self_check(&positions, Origin::Stored)
            .map_err(|failure| restore_failed(failure.step.restore_name(), failure.error))?;
        tracing::debug!(
            target: LOG_TARGET,
            event_name = "case.restored",
            revision = result.revision,
            entries = result.lines.len(),
            positions = result.exposed.len(),
            count = result.grants.len(),
            bytes = bytes.len(),
            duration_ms = started.elapsed_ms(),
            "Expediente de emisión restaurado y comprobado de nuevo"
        );
        Ok(result)
    }
}

/// Una entrega guardada es JSON: texto UTF-8.
fn stored_text(bytes: &[u8]) -> Result<String, Error> {
    String::from_utf8(bytes.to_vec()).map_err(|_| Error::Format)
}

/// Instantánea con una revisión y un rótulo admisibles.
fn read_snapshot(bytes: &[u8]) -> Result<Snapshot, Error> {
    let snapshot: Snapshot = serde_json::from_slice(bytes)
        .map_err(|_| restore_failed("snapshot_json", Error::Format))?;
    // El almacén guarda la revisión en una columna entera con signo.
    if i64::try_from(snapshot.revision).is_err() {
        return Err(restore_failed("revision", Error::Profile));
    }
    if !label_is_valid(&snapshot.label) {
        return Err(restore_failed("label", Error::Profile));
    }
    Ok(snapshot)
}

/// Clave pública que corresponde a la clave privada guardada.
fn restore_key(private_der: &[u8]) -> Result<Value, Error> {
    let secret = SecretKey::from_pkcs8_der(private_der)
        .map_err(|_| restore_failed("private_key", Error::Profile))?;
    public_jwk(&secret).ok_or_else(|| restore_failed("public_key", Error::Profile))
}

/// Lee el recibo de la emisión completa guardada.
fn read_receipt(full: &str) -> Result<Receipt, Error> {
    let compact = full
        .split('~')
        .next()
        .ok_or_else(|| restore_failed("receipt_compact", Error::Format))?;
    let (_, payload) = read_compact(compact).map_err(|e| restore_failed("receipt_compact", e))?;
    let payload = read_document(Document::Receipt, &payload)
        .map_err(|e| restore_failed("receipt_document", e))?;
    let total = format::receipt_total(&payload)
        .ok_or_else(|| restore_failed("receipt_count", Error::Profile))?;
    let version = payload
        .get(format::VERSION)
        .and_then(format::version)
        .ok_or_else(|| restore_failed("receipt_version", Error::Profile))?;
    let id = Sha256Hasher.hash_b64(compact.as_bytes());
    let full =
        SdJwt::parse(full, &Sha256Hasher).map_err(|_| restore_failed("sd_jwt", Error::Profile))?;
    Ok(Receipt {
        total,
        version,
        id,
        full,
    })
}

/// El tramo real son las posiciones con revelación: todas en la v1 y un
/// bloque contiguo dentro del recibo en la v2. Nunca devuelve una lista vacía.
fn real_positions(receipt: &Receipt) -> Result<Vec<u16>, Error> {
    let disclosures = &receipt.full.disclosures;
    let mut all: Vec<u16> = disclosures
        .iter()
        .filter_map(|d| format::claim_position(d.claim_name.as_deref()?))
        .collect();
    all.sort_unstable();
    if all.len() != disclosures.len()
        || all.first().is_none_or(|first| *first == 0)
        || all.last().is_none_or(|last| *last > receipt.total)
        || !all.is_sorted_by(|before, after| before.checked_add(1) == Some(*after))
        || (receipt.version == FIRST_FORMAT_VERSION && all.len() != usize::from(receipt.total))
    {
        return Err(restore_failed("disclosures", Error::Profile));
    }
    Ok(all)
}

/// La emisión completa tiene la forma de una entrega inicial válida.
fn check_structure(receipt: &Receipt, positions: &[u16], full: &str) -> Result<(), Error> {
    let structural = serde_json::to_vec(&delivery_claims(
        receipt.version,
        Operation::Initial,
        &receipt.id,
        positions,
        full,
    ))
    .map_err(|_| restore_failed("structure", Error::Format))?;
    read_document(Document::Delivery, &structural)
        .map(|_| ())
        .map_err(|e| restore_failed("structure", e))
}

/// Mensajes del tramo, tomados de las revelaciones del recibo.
fn restore_lines(full: &SdJwt, positions: &[u16]) -> Result<Vec<FrozenLine>, Error> {
    let missing = || restore_failed("disclosures", Error::Profile);
    let mut lines = Vec::new();
    for &position in positions {
        let name = format::claim_name(position);
        let disclosure = full
            .disclosures
            .iter()
            .find(|d| d.claim_name.as_deref() == Some(&name))
            .ok_or_else(missing)?;
        let (alias, text) = format::line(&disclosure.claim_value).ok_or_else(missing)?;
        lines.push(FrozenLine {
            alias: alias.into(),
            text: text.into(),
        });
    }
    Ok(lines)
}

/// Entrega inicial guardada y las posiciones que expuso.
fn restore_initial(
    stored: Option<String>,
    receipt_id: &str,
) -> Result<(Vec<u8>, BTreeSet<u16>), Error> {
    let initial = stored
        .ok_or_else(|| restore_failed("initial_missing", Error::UnknownReceipt))?
        .into_bytes();
    let first = verify_initial_from(&initial, Origin::Stored)
        .map_err(|e| restore_failed("initial_verify", e))?;
    if first.receipt_id() != receipt_id {
        return Err(restore_failed("initial_receipt", Error::ReceiptConflict));
    }
    Ok((initial, first.positions().into_iter().collect()))
}

/// Ampliaciones guardadas: cada una se verifica y suma su posición a `exposed`.
fn restore_grants(
    stored: BTreeMap<String, String>,
    check: &GrantCheck<'_>,
    exposed: &mut BTreeSet<u16>,
) -> Result<BTreeMap<String, Vec<u8>>, Error> {
    let mut grants = BTreeMap::new();
    for (id, text) in stored {
        let bytes = text.into_bytes();
        for position in granted_positions(&id, &bytes, check)? {
            if check.history.get(&id) != Some(&position) {
                return Err(restore_failed("grant_history", Error::RequestMismatch));
            }
            if !exposed.insert(position) {
                return Err(restore_failed("grant_duplicate", Error::AlreadyExposed));
            }
        }
        grants.insert(id, bytes);
    }
    Ok(grants)
}

/// Posiciones de una ampliación firmada por este expediente para la petición `id`.
fn granted_positions(id: &str, bytes: &[u8], check: &GrantCheck<'_>) -> Result<Vec<u16>, Error> {
    let envelope = Envelope::read(bytes).map_err(|e| restore_failed("grant_envelope", e))?;
    if envelope.kind() != Operation::Grant {
        return Err(restore_failed("grant_kind", Error::Profile));
    }
    let delivery = envelope
        .delivery()
        .ok_or_else(|| restore_failed("grant_envelope", Error::Format))?;
    let (_, payload) = read_compact(delivery).map_err(|e| restore_failed("grant_compact", e))?;
    let payload = read_document(Document::Delivery, &payload)
        .map_err(|e| restore_failed("grant_payload", e))?;
    if DeliveryClaims(&payload).request_id() != Some(id) {
        return Err(restore_failed("grant_request", Error::RequestMismatch));
    }
    let verified = verify(&envelope, check.key, Origin::Stored)
        .map_err(|e| restore_failed("grant_verify", e))?;
    if verified.receipt_id() != check.receipt_id {
        return Err(restore_failed("grant_receipt", Error::ReceiptConflict));
    }
    Ok(verified.positions())
}

/// Las negativas guardadas son posiciones del recibo.
fn check_denied(denied: &BTreeSet<u16>, total: u16) -> Result<(), Error> {
    if denied.iter().any(|p| *p == 0 || *p > total) {
        return Err(restore_failed("denied", Error::Profile));
    }
    Ok(())
}

/// Cada petición del historial es una petición válida de este recibo.
fn check_history(history: &BTreeMap<String, u16>, receipt: &Receipt) -> Result<(), Error> {
    for (id, slot) in history {
        if *slot > receipt.total {
            return Err(restore_failed("history", Error::RequestMismatch));
        }
        let request = serde_json::to_vec(&request_envelope(
            REQUEST_FORMAT_VERSION,
            &receipt.id,
            id,
            *slot,
        ))
        .map_err(|_| restore_failed("history", Error::Format))?;
        read_document(Document::Envelope, &request).map_err(|e| restore_failed("history", e))?;
    }
    Ok(())
}

/// El expediente de emisión guardado no supera de nuevo la verificación:
/// señal de integridad, anotada una sola vez con el paso. Devuelve el mismo
/// error.
fn restore_failed(step: &'static str, error: Error) -> Error {
    tracing::error!(
        target: LOG_TARGET,
        event_name = "case.restore_failed",
        error_code = error.code(),
        step,
        "El expediente de emisión guardado no supera la comprobación"
    );
    error
}
