//! Instantánea del expediente: lo que guarda el almacén cifrado y la
//! verificación completa con la que se recupera.
use super::{LOG_TARGET, Signer, SourceCase, label_is_valid, public_key};
use crate::{
    DeliveryKind, Envelope, Error, FrozenLine, Operation,
    document::{
        Document, PublicKey, delivery_claims, read_compact, read_delivery, read_document,
        read_receipt, request_envelope, stored_text,
    },
    format,
    limits::{FIRST_FORMAT_VERSION, REQUEST_FORMAT_VERSION},
    viewer::{Origin, Receipts, verify, verify_initial_from},
};
use affinidi_sd_jwt::{SdHasher, SdJwt, Sha256Hasher};
use p256::{SecretKey, pkcs8::DecodePrivateKey};
use serde::{Deserialize, Serialize};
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

/// Tramo real de un recibo guardado.
struct Span {
    /// Posiciones de relleno que lo preceden.
    offset: u16,
    /// Posiciones con mensaje, en orden.
    positions: Vec<u16>,
}

/// Lo que la restauración lleva visto de las entregas guardadas.
struct Seen {
    /// Posiciones que ya expuso alguna.
    exposed: BTreeSet<u16>,
    /// Recibo que ya se comprobó.
    receipts: Receipts,
}

/// Lo que debe cumplir cada ampliación guardada.
struct GrantCheck<'a> {
    /// Clave pública del expediente.
    key: &'a PublicKey,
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
        let snapshot = read_snapshot(bytes)?;
        let key = restore_key(&snapshot.private_der)?;
        let receipt = stored_receipt(&snapshot.full)?;
        let Span { offset, positions } = real_span(&receipt)?;
        let lines = signed_lines(&receipt, &positions, &snapshot.full)?;
        // El recibo, que llevan todas las entregas guardadas, se comprueba
        // una vez con cada clave mientras sea el mismo byte a byte.
        let mut receipts = Receipts::default();
        let (initial, exposed) = restore_initial(snapshot.initial, &receipt.id, &mut receipts)?;
        let check = GrantCheck {
            key: &key,
            receipt_id: &receipt.id,
            history: &snapshot.request_history,
        };
        let mut seen = Seen { exposed, receipts };
        let grants = restore_grants(snapshot.grants, &check, &mut seen)?;
        let exposed = seen.exposed;
        check_denied(&snapshot.denied, receipt.total)?;
        check_history(&snapshot.request_history, &receipt)?;
        let result = Self {
            label: snapshot.label.to_string(),
            lines,
            signer: Signer::new(&snapshot.private_der),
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
            .map_err(|failure| restore_failed("self_check_delivery", failure.error))?;
        tracing::debug!(
            target: LOG_TARGET,
            event_name = "case.restored",
            revision = result.revision,
            entries = result.lines.len(),
            positions = result.exposed.len(),
            count = result.grants.len(),
            bytes = bytes.len(),
            "Expediente de emisión restaurado y comprobado de nuevo"
        );
        Ok(result)
    }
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
fn restore_key(private_der: &[u8]) -> Result<PublicKey, Error> {
    let secret = SecretKey::from_pkcs8_der(private_der)
        .map_err(|_| restore_failed("private_key", Error::Profile))?;
    Ok(public_key(&secret))
}

/// Lee el recibo de la emisión completa guardada.
fn stored_receipt(full: &str) -> Result<Receipt, Error> {
    // El recibo es lo que precede a la primera revelación.
    let compact = format::presentation_receipt(full);
    let (_, payload) = read_compact(compact).map_err(|e| restore_failed("receipt_compact", e))?;
    let shape = read_receipt(&payload).map_err(|e| restore_failed("receipt_document", e))?;
    let id = Sha256Hasher.hash_b64(compact.as_bytes());
    let full =
        SdJwt::parse(full, &Sha256Hasher).map_err(|_| restore_failed("sd_jwt", Error::Profile))?;
    Ok(Receipt {
        total: shape.total,
        version: shape.version,
        id,
        full,
    })
}

/// El tramo real son las posiciones con revelación: todas en la v1 y un
/// bloque contiguo dentro del recibo en la v2. Nunca está vacío ni empieza
/// en la posición 0, que no existe.
fn real_span(receipt: &Receipt) -> Result<Span, Error> {
    let invalid = || restore_failed("disclosures", Error::Profile);
    let disclosures = &receipt.full.disclosures;
    let mut all: Vec<u16> = disclosures
        .iter()
        .filter_map(|d| format::claim_position(d.claim_name.as_deref()?))
        .collect();
    all.sort_unstable();
    let offset = all
        .first()
        .and_then(|first| first.checked_sub(1))
        .ok_or_else(invalid)?;
    if all.len() != disclosures.len()
        || all.last().is_none_or(|last| *last > receipt.total)
        || !all.is_sorted_by(|before, after| before.checked_add(1) == Some(*after))
        || (receipt.version == FIRST_FORMAT_VERSION && all.len() != usize::from(receipt.total))
    {
        return Err(invalid());
    }
    Ok(Span {
        offset,
        positions: all,
    })
}

/// Mensajes del tramo, en el orden de sus posiciones. La emisión completa
/// debe tener la forma de una entrega inicial válida de todo el tramo, y de
/// esa misma lectura salen los mensajes: cada revelación ya trae el suyo.
fn signed_lines(
    receipt: &Receipt,
    positions: &[u16],
    full: &str,
) -> Result<Vec<FrozenLine>, Error> {
    let structural = delivery_claims(
        receipt.version,
        Operation::Initial,
        &receipt.id,
        positions,
        full,
    )
    .to_string();
    let mut disclosed = read_delivery(structural.as_bytes())
        .map_err(|e| restore_failed("structure", e))?
        .disclosed;
    disclosed.sort_by_key(|(position, _)| *position);
    Ok(disclosed.into_iter().map(|(_, line)| line).collect())
}

/// Entrega inicial guardada y las posiciones que expuso.
fn restore_initial(
    stored: Option<String>,
    receipt_id: &str,
    receipts: &mut Receipts,
) -> Result<(Vec<u8>, BTreeSet<u16>), Error> {
    let initial = stored
        .ok_or_else(|| restore_failed("initial_missing", Error::UnknownReceipt))?
        .into_bytes();
    let first = verify_initial_from(&initial, Origin::Stored, receipts)
        .map_err(|e| restore_failed("initial_verify", e))?;
    if first.receipt_id() != receipt_id {
        return Err(restore_failed("initial_receipt", Error::ReceiptConflict));
    }
    Ok((initial, first.positions().into_iter().collect()))
}

/// Ampliaciones guardadas: cada una se verifica y suma su posición a las
/// expuestas.
fn restore_grants(
    stored: BTreeMap<String, String>,
    check: &GrantCheck<'_>,
    seen: &mut Seen,
) -> Result<BTreeMap<String, Vec<u8>>, Error> {
    let mut grants = BTreeMap::new();
    for (id, text) in stored {
        let bytes = text.into_bytes();
        for position in granted_positions(&id, &bytes, check, &mut seen.receipts)? {
            if check.history.get(&id) != Some(&position) {
                return Err(restore_failed("grant_history", Error::RequestMismatch));
            }
            if !seen.exposed.insert(position) {
                return Err(restore_failed("grant_duplicate", Error::AlreadyExposed));
            }
        }
        grants.insert(id, bytes);
    }
    Ok(grants)
}

/// Posiciones de una ampliación firmada por este expediente para la petición `id`.
fn granted_positions(
    id: &str,
    bytes: &[u8],
    check: &GrantCheck<'_>,
    receipts: &mut Receipts,
) -> Result<Vec<u16>, Error> {
    let envelope = Envelope::read(bytes).map_err(|e| restore_failed("grant_envelope", e))?;
    let signed = envelope
        .signed()
        .filter(|signed| signed.kind == DeliveryKind::Grant)
        .ok_or_else(|| restore_failed("grant_kind", Error::Profile))?;
    let payload = signed
        .payload()
        .map_err(|e| restore_failed("grant_payload", e))?;
    if payload.request_id.as_deref() != Some(id) {
        return Err(restore_failed("grant_request", Error::RequestMismatch));
    }
    let verified = verify(signed, check.key, Origin::Stored, receipts)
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
        let request = request_envelope(REQUEST_FORMAT_VERSION, &receipt.id, id, *slot).to_string();
        read_document(Document::Envelope, request.as_bytes())
            .map_err(|e| restore_failed("history", e))?;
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
