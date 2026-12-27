//! Expediente de lectura: lo que el receptor ha verificado de un recibo y las
//! ampliaciones que ha pedido e incorporado.
mod origin;
mod permissions;
/// Datos que solo miran las pruebas, con la característica `testing`.
#[cfg(feature = "testing")]
mod probe;
mod request;
mod snapshot;
mod verify;

use crate::{
    Envelope, Error, VisibleLine,
    document::{PublicKey, Sealed},
};
pub(crate) use origin::Origin;
use origin::{Evidence, Rejected};
pub use permissions::{Permissions, Previous, PreviousStatus};
use request::ContextRequest;
pub use request::RequestState;
use std::collections::{BTreeMap, HashMap};

pub(crate) use verify::{Receipts, verify, verify_initial_from};
pub use verify::{verify_initial, verify_initial_envelope};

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
    /// Identificador del recibo: el resumen de su JWS compacto.
    receipt_id: String,
    /// Clave pública con la que se comprobó.
    key: PublicKey,
    /// Número de posiciones del recibo.
    total: u16,
    /// JWS compacto de la entrega exterior.
    outer: String,
    /// Petición a la que responde una ampliación.
    request_id: Option<String>,
    /// Líneas que revela, por posición.
    lines: BTreeMap<u16, RevealedLine>,
}
impl VerifiedDelivery {
    /// Identificador del recibo.
    pub fn receipt_id(&self) -> &str {
        &self.receipt_id
    }
    /// Posiciones que esta entrega revela.
    pub fn positions(&self) -> Vec<u16> {
        self.lines.keys().copied().collect()
    }
}

/// Entrega inicial comprobada junto a los bytes exactos de su sobre, que son
/// los que el expediente guarda. Solo la construye la verificación: lo que
/// se comprobó y lo que se guarda no pueden ser cosas distintas.
pub struct VerifiedInitial {
    /// Lo comprobado.
    delivery: VerifiedDelivery,
    /// Bytes del sobre tal como llegaron.
    envelope: Vec<u8>,
}
impl VerifiedInitial {
    /// Identificador del recibo.
    pub fn receipt_id(&self) -> &str {
        self.delivery.receipt_id()
    }
    /// Posiciones que la entrega revela.
    pub fn positions(&self) -> Vec<u16> {
        self.delivery.positions()
    }
}

/// Expediente de lectura: el recibo, lo que cada entrega ha revelado, las
/// peticiones hechas y el cotejo con la fuente. Solo sale de la memoria
/// cifrado por el almacén.
#[derive(Clone)]
pub struct ViewerCase {
    /// Identificador del recibo: el resumen de su JWS compacto.
    receipt_id: String,
    /// Clave pública de la fuente, fijada por la entrega inicial.
    key: PublicKey,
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
    /// Número de cambios guardables del expediente.
    pub fn revision(&self) -> u64 {
        self.revision
    }
    /// Abre un expediente de lector a partir de una entrega inicial verificada.
    pub fn open(initial: VerifiedInitial) -> Self {
        let VerifiedInitial { delivery, envelope } = initial;
        Self {
            receipt_id: delivery.receipt_id,
            key: delivery.key,
            total: delivery.total,
            initial: delivery.outer.clone(),
            applied: BTreeMap::from([(delivery.outer, envelope)]),
            pending: HashMap::new(),
            requests: BTreeMap::new(),
            lines: delivery.lines,
            comparison: Comparison::Pending,
            revision: 0,
        }
    }
    /// Identificador del recibo.
    pub fn receipt_id(&self) -> &str {
        &self.receipt_id
    }
    /// Estado del cotejo del recibo.
    pub fn comparison(&self) -> Comparison {
        self.comparison
    }
    /// Anota el cotejo y dice cómo queda: coincide solo si `dictated` es el
    /// identificador de este recibo. La referencia se dicta o se pega, así
    /// que los espacios de alrededor no cuentan; es la única normalización
    /// y se hace aquí, igual para quien use el expediente. Que no coincida
    /// no es un fallo: es el resultado, y deja el expediente en pausa.
    pub fn compare_receipt(&mut self, dictated: &str) -> Comparison {
        self.revision += 1;
        self.comparison = if dictated.trim() == self.receipt_id {
            Comparison::Matched
        } else {
            Comparison::Mismatch
        };
        self.comparison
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
    /// Comprueba una entrega que llega de fuera y la incorpora al expediente
    /// en memoria. No anuncia el resultado: quien llama sabe si es una vista
    /// previa que descartará o una incorporación que va a guardar, y lo
    /// registra. Los rechazos sí constan aquí, una sola vez.
    pub fn incorporate(&mut self, bytes: &[u8]) -> Result<ImportResult, Error> {
        self.apply_bytes(bytes, Origin::External, &mut Receipts::default())
    }
    /// Como [`Self::incorporate`], con el sobre que quien llama ya leyó.
    pub fn incorporate_envelope(&mut self, envelope: &Envelope) -> Result<ImportResult, Error> {
        self.apply(envelope, Origin::External, &mut Receipts::default())
    }
    /// Lo que [`Self::incorporate`] diría de una entrega inicial que quien
    /// llama ya verificó, sin verificarla otra vez. Una entrega inicial
    /// nunca cambia un expediente que ya existe: o es la suya, y entonces
    /// ya estaba incorporada, o se rechaza, y el rechazo consta aquí.
    pub fn holds_initial(&self, initial: &VerifiedInitial) -> Result<(), Error> {
        self.held_initial(&initial.delivery, Origin::External)
    }
    /// Lee el sobre de una entrega que llega de fuera o que ya estaba
    /// guardada y la incorpora.
    fn apply_bytes(
        &mut self,
        bytes: &[u8],
        origin: Origin,
        receipts: &mut Receipts,
    ) -> Result<ImportResult, Error> {
        let envelope =
            Envelope::read(bytes).map_err(|e| delivery_rejected(origin, "envelope", e))?;
        self.apply(&envelope, origin, receipts)
    }
    /// Incorpora la entrega de un sobre ya leído, llegue de fuera o estuviera
    /// guardada: la restauración repite este paso por cada una, con lo que
    /// lleva comprobado en `receipts`. Los rechazos se registran aquí, una
    /// sola vez; los de firma ya constan en la verificación.
    fn apply(
        &mut self,
        envelope: &Envelope,
        origin: Origin,
        receipts: &mut Receipts,
    ) -> Result<ImportResult, Error> {
        let grant = match envelope.sealed() {
            Sealed::Initial(signed, key) => {
                let initial = verify(signed, key, origin, receipts)?;
                self.held_initial(&initial, origin)?;
                return Ok(ImportResult::AlreadyApplied);
            }
            Sealed::Grant(signed) => verify(signed, &self.key, origin, receipts)?,
            // Una petición no es una entrega.
            Sealed::Request(_) => return Err(delivery_rejected(origin, "kind", Error::Format)),
        };
        self.same_receipt(&grant, origin)?;
        if self.applied.contains_key(&grant.outer) {
            return Ok(ImportResult::AlreadyApplied);
        }
        self.extend_with(grant, envelope.bytes(), origin)?;
        Ok(ImportResult::Applied)
    }
    /// La entrega verificada es del recibo de este expediente. El
    /// identificador es el resumen del recibo firmado, que la verificación
    /// ya cotejó: el mismo identificador es el mismo recibo, y por eso el
    /// expediente no guarda otra copia para compararla.
    fn same_receipt(&self, verified: &VerifiedDelivery, origin: Origin) -> Result<(), Error> {
        if verified.receipt_id != self.receipt_id {
            return Err(delivery_rejected(origin, "receipt", Error::ReceiptConflict));
        }
        Ok(())
    }
    /// La entrega inicial verificada es la que abrió este expediente. Otra
    /// del mismo recibo sería una segunda entrega inicial, que no existe.
    fn held_initial(&self, initial: &VerifiedDelivery, origin: Origin) -> Result<(), Error> {
        self.same_receipt(initial, origin)?;
        if !self.applied.contains_key(&initial.outer) {
            let conflict = Error::ReceiptConflict;
            return Err(delivery_rejected(origin, "second_initial", conflict));
        }
        Ok(())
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
        // Una ampliación responde a una petición pendiente y revela su
        // posición. Una petición pendiente lo es siempre de una posición
        // privada: satisfacerla la retira de aquí, y una segunda ampliación
        // de la misma petición ya no encuentra a qué responder. Lo que no
        // nombrara ninguna petición o no revelara nada tampoco respondería a
        // ninguna: es el mismo rechazo, sin casos aparte.
        let revealed = grant.lines.keys().next().copied();
        let answered = grant
            .request_id
            .zip(revealed)
            .filter(|(id, position)| self.pending.get(id) == Some(position));
        let Some((request_id, _)) = answered else {
            return Err(delivery_rejected("request", Error::RequestMismatch));
        };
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
