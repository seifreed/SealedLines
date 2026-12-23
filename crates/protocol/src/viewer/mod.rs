//! Expediente de lectura: lo que el receptor ha verificado de un recibo y las
//! ampliaciones que ha pedido e incorporado.
mod request;
mod snapshot;
mod verify;

use crate::{Document, Error, Operation, VisibleLine, read_document};
use request::ContextRequest;
pub use request::RequestState;
use serde_json::Value;
use std::collections::{BTreeMap, HashMap};

pub use verify::verify_initial;
pub(crate) use verify::{verify, verify_initial_from};

/// Destino de registro de todo el visor: el componente del diagnóstico es el
/// módulo, no el archivo que emite el evento.
pub(crate) const LOG_TARGET: &str = module_path!();

/// De dónde viene lo que se comprueba. Solo decide el nivel del registro,
/// nunca el resultado: un archivo ajeno rechazado es un aviso; estado propio
/// que no supera de nuevo la comprobación baja a DEBUG, porque quien lo
/// restaura deja el único evento de integridad.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Origin {
    /// Archivo o códigos que llegan de fuera.
    External,
    /// Datos que este mismo equipo guardó.
    Stored,
}

/// Comprueba de nuevo una entrega que este mismo equipo guardó, con la clave
/// de su recibo. Un fallo es de integridad del estado propio, no un rechazo
/// de un archivo ajeno: quien la restaura deja el único evento.
pub fn verify_stored(envelope: &Value, key: &Value) -> Result<VerifiedDelivery, Error> {
    verify(envelope, key, Origin::Stored)
}

/// Cotejo del identificador del recibo que hace el lector.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Comparison {
    Pending,
    Matched,
    Mismatch,
}
/// Efecto de incorporar una entrega al expediente del lector.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImportResult {
    Applied,
    AlreadyApplied,
}
impl ImportResult {
    /// Nombre fijo para el registro.
    fn name(self) -> &'static str {
        match self {
            Self::Applied => "applied",
            Self::AlreadyApplied => "already_applied",
        }
    }
}

/// Clase de entrega: la inicial abre el expediente, una ampliación lo extiende.
#[derive(Clone, Copy, PartialEq, Eq)]
enum DeliveryKind {
    Initial,
    Grant,
}
impl DeliveryKind {
    /// Valor de `kind` en el sobre y en la entrega firmada.
    fn from_name(name: &str) -> Option<Self> {
        match Operation::parse(name)? {
            Operation::Initial => Some(Self::Initial),
            Operation::Grant => Some(Self::Grant),
            Operation::Request => None,
        }
    }
    fn name(self) -> &'static str {
        match self {
            Self::Initial => Operation::Initial,
            Self::Grant => Operation::Grant,
        }
        .as_str()
    }
}

/// Línea que una entrega ha revelado.
#[derive(Clone)]
struct RevealedLine {
    alias: String,
    text: String,
}

/// No ofrece cuerpos: la proyección solo existe después de incorporar la entrega.
pub struct VerifiedDelivery {
    kind: DeliveryKind,
    receipt_id: String,
    /// JWS compacto del recibo.
    receipt: String,
    key: Value,
    /// Número de posiciones del recibo.
    n: u16,
    /// JWS compacto de la entrega exterior.
    outer: String,
    request_id: Option<String>,
    envelope: Vec<u8>,
    lines: BTreeMap<u16, RevealedLine>,
    version: u8,
}
impl VerifiedDelivery {
    /// Versión de formato: en la 2 una posición privada puede ser relleno.
    pub fn format_version(&self) -> u8 {
        self.version
    }
    /// Identificador del recibo.
    pub fn receipt_id(&self) -> &str {
        &self.receipt_id
    }
    /// Posiciones que esta entrega revela.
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
    /// JWS compacto de la entrega inicial: clave de su sobre en `applied`.
    initial: String,
    /// Sobres incorporados, por el JWS compacto de su entrega.
    applied: BTreeMap<String, Vec<u8>>,
    /// Posición que espera cada petición activa, por identificador.
    pending: HashMap<String, u16>,
    requests: BTreeMap<u16, ContextRequest>,
    lines: BTreeMap<u16, RevealedLine>,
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
    /// Número de cambios guardables del expediente.
    pub fn revision(&self) -> u64 {
        self.revision
    }
    /// Abre un expediente de lector a partir de una entrega inicial verificada.
    pub fn open(delivery: VerifiedDelivery) -> Result<Self, Error> {
        if delivery.kind != DeliveryKind::Initial {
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
    /// Identificador del recibo.
    pub fn receipt_id(&self) -> &str {
        &self.receipt_id
    }
    /// Estado del cotejo del recibo.
    pub fn comparison(&self) -> Comparison {
        self.comparison
    }
    /// Anota el cotejo: coincide solo si `id` es el identificador de este recibo.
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
    /// Todas las posiciones del recibo, reveladas o privadas, en orden.
    pub fn visible_lines(&self) -> Vec<VisibleLine> {
        (1..=self.n)
            .map(|position| match self.lines.get(&position) {
                Some(line) => VisibleLine::Revealed {
                    position,
                    alias: line.alias.clone(),
                    text: line.text.clone(),
                },
                None => VisibleLine::Private { position },
            })
            .collect()
    }
    /// Comprueba una entrega que llega de fuera y la incorpora al expediente.
    pub fn incorporate(&mut self, bytes: &[u8]) -> Result<ImportResult, Error> {
        let result = self.apply(bytes, Origin::External)?;
        match result {
            ImportResult::Applied => tracing::info!(
                event_name = "delivery.incorporated",
                result = result.name(),
                bytes = bytes.len(),
                revision = self.revision,
                "Entrega incorporada al expediente"
            ),
            ImportResult::AlreadyApplied => tracing::debug!(
                event_name = "delivery.incorporated",
                result = result.name(),
                bytes = bytes.len(),
                "Entrega ya incorporada; sin cambios"
            ),
        }
        Ok(result)
    }
    /// Mismas comprobaciones y mismo cambio de estado que [`Self::incorporate`],
    /// para un candidato que solo sirve de vista previa y se descarta: nada se
    /// ha guardado, así que no se anuncia una incorporación.
    pub fn preview_delivery(&mut self, bytes: &[u8]) -> Result<ImportResult, Error> {
        let result = self.apply(bytes, Origin::External)?;
        tracing::debug!(
            event_name = "delivery.previewed",
            result = result.name(),
            bytes = bytes.len(),
            "Entrega comprobada para la vista previa; nada guardado"
        );
        Ok(result)
    }
    /// Como [`Self::incorporate`], para la aplicación: el expediente aún no
    /// está guardado y la transición la anuncia quien lo guarda.
    pub fn incorporate_unsaved(&mut self, bytes: &[u8]) -> Result<ImportResult, Error> {
        let result = self.apply(bytes, Origin::External)?;
        tracing::debug!(
            event_name = "delivery.incorporated",
            result = result.name(),
            bytes = bytes.len(),
            revision = self.revision,
            "Entrega incorporada en memoria; pendiente de guardar"
        );
        Ok(result)
    }
    /// Incorpora sin anunciar el resultado: la restauración repite este paso por
    /// cada entrega guardada. Los rechazos sí se registran aquí, una sola vez; los
    /// de firma ya quedan registrados en la verificación.
    fn apply(&mut self, bytes: &[u8], origin: Origin) -> Result<ImportResult, Error> {
        let delivery_rejected = |reason, error| delivery_rejected(origin, reason, error);
        let envelope = read_document(Document::Envelope, bytes)
            .map_err(|e| delivery_rejected("envelope", e))?;
        let kind = envelope["kind"]
            .as_str()
            .and_then(DeliveryKind::from_name)
            .ok_or_else(|| delivery_rejected("kind", Error::Format))?;
        let verified = match kind {
            DeliveryKind::Initial => verify_initial_from(bytes, origin)?,
            DeliveryKind::Grant => verify(&envelope, &self.key, origin)?,
        };
        if verified.receipt_id != self.receipt_id || verified.receipt != self.receipt {
            return Err(delivery_rejected("receipt", Error::ReceiptConflict));
        }
        if self.applied.contains_key(&verified.outer) {
            return Ok(ImportResult::AlreadyApplied);
        }
        if kind == DeliveryKind::Initial {
            return Err(delivery_rejected("second_initial", Error::ReceiptConflict));
        }
        if verified.key != self.key {
            return Err(delivery_rejected("key", Error::ReceiptConflict));
        }
        self.extend_with(verified, bytes, origin)?;
        Ok(ImportResult::Applied)
    }
    /// Añade las líneas de una ampliación ya verificada de este recibo, si
    /// responde a una petición activa de este expediente.
    fn extend_with(
        &mut self,
        grant: VerifiedDelivery,
        envelope: &[u8],
        origin: Origin,
    ) -> Result<(), Error> {
        let delivery_rejected = |reason, error| delivery_rejected(origin, reason, error);
        if !self.can_exchange() {
            return Err(delivery_rejected("blocked", Error::CompareMismatch));
        }
        let request_id = grant
            .request_id
            .ok_or_else(|| delivery_rejected("request_id", Error::RequestMismatch))?;
        let position = *grant
            .lines
            .keys()
            .next()
            .ok_or_else(|| delivery_rejected("positions", Error::Profile))?;
        if self.pending.get(&request_id) != Some(&position) || self.lines.contains_key(&position) {
            return Err(delivery_rejected("request", Error::RequestMismatch));
        }
        self.lines.extend(grant.lines);
        self.pending.remove(&request_id);
        self.applied.insert(grant.outer, envelope.to_vec());
        self.revision += 1;
        Ok(())
    }
}

/// Entrega válida que este expediente no puede aceptar.
fn delivery_rejected(origin: Origin, reason: &'static str, error: Error) -> Error {
    if origin == Origin::Stored {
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

#[cfg(test)]
mod tests;
