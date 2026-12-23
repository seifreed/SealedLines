//! Expediente de lectura: lo que el receptor ha verificado de un recibo y las
//! ampliaciones que ha pedido e incorporado.
mod origin;
mod request;
mod snapshot;
mod verify;

use crate::{Envelope, Error, Operation, VisibleLine};
pub(crate) use origin::Origin;
use origin::{Evidence, Rejected};
use request::ContextRequest;
pub use request::RequestState;
use serde_json::Value;
use std::collections::{BTreeMap, HashMap};

pub use verify::verify_initial;
pub(crate) use verify::{verify, verify_initial_from};

/// Destino de registro de todo el visor: el componente del diagnóstico es el
/// módulo, no el archivo que emite el evento.
pub(crate) const LOG_TARGET: &str = module_path!();

/// Cotejo del identificador del recibo que hace el lector.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Comparison {
    /// Aún no se ha cotejado.
    Pending,
    /// El identificador dictado es el del recibo.
    Matched,
    /// El identificador dictado es otro: el expediente queda en pausa.
    Mismatch,
}
/// Efecto de incorporar una entrega al expediente del lector.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImportResult {
    /// La entrega era nueva y cambió el expediente.
    Applied,
    /// La entrega ya estaba incorporada: nada cambia.
    AlreadyApplied,
}
impl ImportResult {
    /// Palabra fija para el registro.
    pub fn token(self) -> &'static str {
        match self {
            Self::Applied => "applied",
            Self::AlreadyApplied => "already_applied",
        }
    }
}

/// Clase de entrega: la inicial abre el expediente, una ampliación lo extiende.
#[derive(Clone, Copy, PartialEq, Eq)]
enum DeliveryKind {
    /// Primera entrega de un recibo.
    Initial,
    /// Ampliación concedida a una petición.
    Grant,
}
impl DeliveryKind {
    /// Clase de entrega de una operación; una petición no es una entrega.
    fn of(operation: Operation) -> Option<Self> {
        match operation {
            Operation::Initial => Some(Self::Initial),
            Operation::Grant => Some(Self::Grant),
            Operation::Request => None,
        }
    }
    /// Palabra fija para el registro: la de su operación.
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
    /// Alias del participante.
    alias: String,
    /// Texto del mensaje.
    text: String,
}

/// No ofrece cuerpos: la proyección solo existe después de incorporar la entrega.
pub struct VerifiedDelivery {
    /// Entrega inicial o ampliación.
    kind: DeliveryKind,
    /// Identificador del recibo.
    receipt_id: String,
    /// JWS compacto del recibo.
    receipt: String,
    /// Clave pública con la que se comprobó.
    key: Value,
    /// Número de posiciones del recibo.
    total: u16,
    /// JWS compacto de la entrega exterior.
    outer: String,
    /// Petición a la que responde una ampliación.
    request_id: Option<String>,
    /// Bytes del sobre.
    envelope: Vec<u8>,
    /// Líneas que revela, por posición.
    lines: BTreeMap<u16, RevealedLine>,
}
impl VerifiedDelivery {
    /// Versión de formato: en la 2 una posición privada puede ser relleno.
    #[cfg(feature = "testing")]
    pub fn format_version(&self) -> u8 {
        verify::receipt_version(&self.receipt)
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

/// Expediente de lectura: el recibo, lo que cada entrega ha revelado, las
/// peticiones hechas y el cotejo con la fuente. Solo sale de la memoria
/// cifrado por el almacén.
#[derive(Clone)]
pub struct ViewerCase {
    /// Identificador del recibo.
    receipt_id: String,
    /// JWS compacto del recibo.
    receipt: String,
    /// Clave pública de la fuente, fijada por la entrega inicial.
    key: Value,
    /// Número de posiciones del recibo.
    total: u16,
    /// JWS compacto de la entrega inicial: clave de su sobre en `applied`.
    initial: String,
    /// Sobres incorporados, por el JWS compacto de su entrega.
    applied: BTreeMap<String, Vec<u8>>,
    /// Posición que espera cada petición activa, por identificador.
    pending: HashMap<String, u16>,
    /// Petición hecha para cada posición.
    requests: BTreeMap<u16, ContextRequest>,
    /// Líneas reveladas, por posición.
    lines: BTreeMap<u16, RevealedLine>,
    /// Estado del cotejo con la fuente.
    comparison: Comparison,
    /// Número de cambios guardables.
    revision: u64,
}
impl ViewerCase {
    /// Versión de formato del recibo. En la 2 el número de posiciones es un
    /// cubo fijo y una posición privada puede ser relleno sin mensaje.
    #[cfg(feature = "testing")]
    pub fn format_version(&self) -> u8 {
        verify::receipt_version(&self.receipt)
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
            total: delivery.total,
            initial: delivery.outer.clone(),
            applied: BTreeMap::from([(delivery.outer, delivery.envelope)]),
            pending: HashMap::new(),
            requests: BTreeMap::new(),
            lines: delivery.lines,
            comparison: Comparison::Pending,
            revision: 0,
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
        (1..=self.total)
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
                result = result.token(),
                bytes = bytes.len(),
                revision = self.revision,
                "Entrega incorporada al expediente"
            ),
            ImportResult::AlreadyApplied => tracing::debug!(
                event_name = "delivery.incorporated",
                result = result.token(),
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
            result = result.token(),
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
            result = result.token(),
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
        let envelope = Envelope::read(bytes).map_err(|e| delivery_rejected("envelope", e))?;
        let kind = DeliveryKind::of(envelope.kind())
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
    let evidence = Evidence {
        reason: Some(reason),
        ..Evidence::default()
    };
    origin.log_rejected(Rejected::Incorporation, evidence, error)
}

#[cfg(test)]
mod tests;
