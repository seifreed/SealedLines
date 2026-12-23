//! Instantánea del expediente de lectura para el almacén cifrado, y su
//! restauración: nada de lo guardado se da por bueno sin comprobarlo de nuevo.
use super::{
    Comparison, ImportResult, LOG_TARGET, Origin, ViewerCase, request::ContextRequest,
    verify_initial_from,
};
use crate::{Envelope, Error, Operation};
use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

/// Códigos de [`Comparison`] en la instantánea.
const COMPARISON_PENDING: u8 = 0;
/// Código de [`Comparison::Matched`].
const COMPARISON_MATCHED: u8 = 1;
/// Código de [`Comparison::Mismatch`].
const COMPARISON_MISMATCH: u8 = 2;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Snapshot {
    initial: String,
    deliveries: Vec<String>,
    /// Posición, sobre de la petición y si sigue activa.
    requests: Vec<(u16, String, bool)>,
    comparison: u8,
    revision: u64,
}

impl ViewerCase {
    /// Estado completo del expediente del lector para guardarlo cifrado.
    pub fn snapshot(&self) -> Result<Zeroizing<Vec<u8>>, Error> {
        let initial = self.applied.get(&self.initial).ok_or(Error::Profile)?;
        let snapshot = Snapshot {
            initial: stored_text(initial)?,
            deliveries: self
                .applied
                .iter()
                .filter(|(jws, _)| **jws != self.initial)
                .map(|(_, envelope)| stored_text(envelope))
                .collect::<Result<_, _>>()?,
            requests: self
                .requests
                .iter()
                .map(|(position, request)| {
                    stored_text(&request.envelope)
                        .map(|envelope| (*position, envelope, request.active))
                })
                .collect::<Result<_, _>>()?,
            revision: self.revision,
            comparison: match self.comparison {
                Comparison::Pending => COMPARISON_PENDING,
                Comparison::Matched => COMPARISON_MATCHED,
                Comparison::Mismatch => COMPARISON_MISMATCH,
            },
        };
        serde_json::to_vec(&snapshot)
            .map(Zeroizing::new)
            .map_err(|_| Error::Format)
    }

    /// Recupera un expediente guardado repitiendo toda la verificación: nada
    /// de la instantánea se da por bueno.
    pub fn restore(bytes: &[u8]) -> Result<Self, Error> {
        let started = crate::metrics::start();
        // Estado propio (`Origin::Stored`): un fallo es de integridad
        // (`case.restore_failed`), no un rechazo de un archivo ajeno.
        let snapshot: Snapshot = serde_json::from_slice(bytes)
            .map_err(|_| restore_failed("snapshot_json", Error::Format))?;
        let initial = verify_initial_from(snapshot.initial.as_bytes(), Origin::Stored)
            .map_err(|e| restore_failed("initial_verify", e))?;
        let mut case = Self::open(initial).map_err(|e| restore_failed("initial_open", e))?;
        for (position, envelope, active) in snapshot.requests {
            case.restore_request(position, envelope, active)?;
        }
        case.reapply_deliveries(&snapshot.deliveries)?;
        case.forget_cancelled_requests();
        case.revision = restored_revision(snapshot.revision)?;
        case.comparison = restored_comparison(snapshot.comparison)?;
        tracing::debug!(
            target: LOG_TARGET,
            event_name = "case.restored",
            revision = case.revision,
            entries = case.total,
            positions = case.lines.len(),
            pending = case.pending.len(),
            count = snapshot.deliveries.len(),
            bytes = bytes.len(),
            duration_ms = started.elapsed_ms(),
            "Expediente de lectura restaurado y comprobado de nuevo"
        );
        Ok(case)
    }

    /// Vuelve a registrar una petición guardada, como pendiente: las canceladas
    /// se retiran después de incorporar las entregas.
    fn restore_request(
        &mut self,
        position: u16,
        envelope: String,
        active: bool,
    ) -> Result<(), Error> {
        let request = Envelope::read(envelope.as_bytes())
            .map_err(|e| restore_failed("request_document", e))?;
        let declared = request
            .declared()
            .map_err(|e| restore_failed("request_binding", e))?;
        if request.kind() != Operation::Request
            || declared.receipt_id != self.receipt_id
            || declared.positions != [position]
            || position == 0
            || position > self.total
            || self.lines.contains_key(&position)
            || self.requests.contains_key(&position)
        {
            return Err(restore_failed("request_binding", Error::RequestMismatch));
        }
        let id = declared
            .request_id
            .ok_or_else(|| restore_failed("request_id", Error::Format))?;
        if self.pending.insert(id.clone(), position).is_some() {
            return Err(restore_failed("request_duplicate", Error::RequestMismatch));
        }
        self.requests.insert(
            position,
            ContextRequest {
                id,
                envelope: envelope.into_bytes(),
                active,
            },
        );
        Ok(())
    }

    /// Incorpora de nuevo cada ampliación guardada, con todas sus
    /// comprobaciones. Ninguna puede estar repetida.
    fn reapply_deliveries(&mut self, deliveries: &[String]) -> Result<(), Error> {
        for delivery in deliveries {
            let result = self
                .apply(delivery.as_bytes(), Origin::Stored)
                .map_err(|e| restore_failed("delivery", e))?;
            if result != ImportResult::Applied {
                return Err(restore_failed("delivery_duplicate", Error::Profile));
            }
        }
        Ok(())
    }

    /// Una petición cancelada se conserva, pero deja de esperar ampliación.
    fn forget_cancelled_requests(&mut self) {
        for request in self.requests.values() {
            if !request.active {
                self.pending.remove(&request.id);
            }
        }
    }
}

/// Los sobres son JSON: se guardan como texto dentro de la instantánea.
fn stored_text(envelope: &[u8]) -> Result<String, Error> {
    String::from_utf8(envelope.to_vec()).map_err(|_| Error::Format)
}

/// El almacén guarda la revisión en una columna entera con signo.
fn restored_revision(revision: u64) -> Result<u64, Error> {
    if i64::try_from(revision).is_err() {
        return Err(restore_failed("revision", Error::Profile));
    }
    Ok(revision)
}

fn restored_comparison(code: u8) -> Result<Comparison, Error> {
    match code {
        COMPARISON_PENDING => Ok(Comparison::Pending),
        COMPARISON_MATCHED => Ok(Comparison::Matched),
        COMPARISON_MISMATCH => Ok(Comparison::Mismatch),
        _ => Err(restore_failed("comparison", Error::Profile)),
    }
}

/// El expediente de lectura guardado no supera de nuevo la verificación:
/// señal de integridad, anotada una sola vez con el paso. Devuelve el mismo
/// error.
fn restore_failed(step: &'static str, error: Error) -> Error {
    tracing::error!(
        target: LOG_TARGET,
        event_name = "case.restore_failed",
        error_code = error.code(),
        step,
        "El expediente de lectura guardado no supera la comprobación"
    );
    error
}
