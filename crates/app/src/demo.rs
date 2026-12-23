//! Ejemplo ficticio en memoria: una fuente y un lector sintéticos que
//! recorren entrega, petición, ampliación y rechazo de copias alteradas.
//! No usa almacén ni archivos.
use super::ports::Clock;
use sealedlines_protocol::{
    Decision, Error, FrozenLine, SourceCase, ViewerCase, VisibleLine, altered_copy, verify_initial,
};

/// Mensaje del tramo que se entrega al principio y mensaje que el lector pide
/// después, por su número de orden. Su posición en el recibo la decide la
/// emisión: [`Demo::script`].
const DELIVERED_MESSAGE: u16 = 3;
const REQUESTED_MESSAGE: u16 = 2;

/// Etapa del ejemplo. Su número es el que recibe la interfaz.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    /// Entrega inicial hecha.
    Delivered,
    /// Petición pendiente de la decisión de la fuente.
    Requested,
    /// Ampliación incorporada.
    Granted,
}
impl Stage {
    /// Número de la etapa, tal como lo recibe la interfaz.
    pub fn number(self) -> u8 {
        match self {
            Self::Delivered => 0,
            Self::Requested => 1,
            Self::Granted => 2,
        }
    }
}

/// Guion del ejemplo: qué posición entrega la fuente al principio, cuál pide
/// después el lector y cuáles no se entregan nunca.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Script {
    /// Posición de la entrega inicial.
    pub delivered: u16,
    /// Posición que el lector pide.
    pub requested: u16,
    /// Posiciones que siguen privadas cuando el ejemplo termina.
    pub withheld: Vec<u16>,
}

/// Fallo del ejemplo ficticio.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DemoError {
    /// Rechazo del dominio.
    Protocol(Error),
    /// La entrega ficticia no llegó a firmarse.
    NotIssued,
    /// No hay petición pendiente que decidir.
    NoRequest,
    /// No hay ninguna entrega que alterar.
    NoDelivery,
    /// Un documento del ejemplo no es texto.
    Encoding,
    /// Aún no se ha autorizado el contexto ficticio.
    NotGranted,
    /// El verificador aceptó una copia que debía rechazar.
    VerifierAccepted,
}
impl From<Error> for DemoError {
    fn from(error: Error) -> Self {
        Self::Protocol(error)
    }
}

/// Copia que el lector ficticio debe rechazar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Forgery {
    /// Otro recibo del mismo tramo, emitido para otro destinatario.
    OtherReceipt,
    /// La última entrega con el texto cambiado después de firmar.
    Tampered,
}
impl Forgery {
    /// Palabra fija para el diagnóstico.
    pub fn name(self) -> &'static str {
        match self {
            Self::OtherReceipt => "other_receipt",
            Self::Tampered => "tampered",
        }
    }
}

/// Lo que ocurrió al avanzar un paso del ejemplo.
pub enum Step {
    /// El lector pidió el mensaje privado.
    Asked {
        /// Tramo de la fuente con lo que quedaría a la vista si lo concede.
        lines: Vec<VisibleLine>,
    },
    /// La fuente concedió la petición.
    Granted,
    /// La fuente la denegó.
    Denied,
    /// El ejemplo ya terminó: no hay nada que avanzar.
    Idle,
}

/// Estado del ejemplo ficticio: una fuente y un lector sintéticos en memoria.
pub struct Demo {
    /// Entregas que la fuente ha emitido, en orden.
    deliveries: Vec<Vec<u8>>,
    source: SourceCase,
    viewer: ViewerCase,
    /// Petición del lector pendiente de decisión.
    request: Option<Vec<u8>>,
    stage: Stage,
}

/// Conversación sintética del ejemplo.
fn conversation() -> Vec<FrozenLine> {
    vec![
        FrozenLine {
            alias: "A".into(),
            text: "La cita es el martes.".into(),
        },
        FrozenLine {
            alias: "A".into(),
            text: "Voy a denunciar el vertido.".into(),
        },
        FrozenLine {
            alias: "B".into(),
            text: "Si haces eso, no vuelvas mañana.".into(),
        },
    ]
}

/// Emite la entrega inicial de un mensaje del tramo para un destinatario.
fn deliver(source: &mut SourceCase, clock: &dyn Clock) -> Result<Vec<u8>, DemoError> {
    let delivered = source.position_of(DELIVERED_MESSAGE);
    let preview = source.preview_initial(&[delivered], clock.now())?;
    let decision = Decision::Approve { confirm_all: false };
    let issued = source
        .decide(preview, decision, clock.now())?
        .ok_or(DemoError::NotIssued)?;
    Ok(issued.bytes)
}

/// Un documento del ejemplo como texto para enseñarlo.
fn text(bytes: &[u8]) -> Result<String, DemoError> {
    String::from_utf8(bytes.to_vec()).map_err(|_| DemoError::Encoding)
}

impl Demo {
    /// Emite la conversación ficticia y entrega un mensaje al lector ficticio.
    pub fn start(clock: &dyn Clock) -> Result<Self, DemoError> {
        let mut source = SourceCase::new_v2(conversation(), "Ejemplo ficticio".into())?;
        let initial = deliver(&mut source, clock)?;
        let viewer = ViewerCase::open(verify_initial(&initial)?)?;
        Ok(Self {
            deliveries: vec![initial],
            source,
            viewer,
            request: None,
            stage: Stage::Delivered,
        })
    }
    /// Etapa en la que está el ejemplo.
    pub fn stage(&self) -> Stage {
        self.stage
    }
    /// Posiciones ya entregadas que la fuente ficticia tiene delante mientras
    /// decide; fuera de ese paso no hay nada que señalar.
    pub fn authorized(&self) -> Vec<u16> {
        if self.stage == Stage::Requested {
            self.source.authorized()
        } else {
            Vec::new()
        }
    }
    /// Posición que el lector ficticio ha pedido, desde que la pide.
    pub fn proposed(&self) -> Vec<u16> {
        if self.stage == Stage::Delivered {
            Vec::new()
        } else {
            vec![self.source.position_of(REQUESTED_MESSAGE)]
        }
    }
    /// El guion que sigue el ejemplo, con las mismas posiciones que entrega
    /// y pide al avanzar.
    pub fn script(&self) -> Script {
        let delivered = self.source.position_of(DELIVERED_MESSAGE);
        let requested = self.source.position_of(REQUESTED_MESSAGE);
        let span = (1..).take(self.source.private_lines().len());
        Script {
            delivered,
            requested,
            withheld: span
                .map(|ordinal| self.source.position_of(ordinal))
                .filter(|position| ![delivered, requested].contains(position))
                .collect(),
        }
    }
    /// El tramo de la fuente ficticia con lo ya entregado a la vista. De él
    /// sale el recuento de exposición, que cuenta mensajes: el lector ve
    /// además el relleno del recibo, que no es ningún mensaje.
    pub fn delivered_span(&self) -> Vec<VisibleLine> {
        self.source.span_with(&self.source.authorized())
    }
    /// Expediente del lector ficticio.
    pub fn viewer(&self) -> &ViewerCase {
        &self.viewer
    }
    /// Entregas que la fuente ficticia ha emitido.
    #[cfg(feature = "testing")]
    pub fn files(&self) -> &[Vec<u8>] {
        &self.deliveries
    }
    /// Todo lo que el destinatario ficticio conoce, como texto: las entregas
    /// y, si la hay, su petición.
    pub fn recipient_files(&self) -> Result<Vec<String>, DemoError> {
        self.deliveries
            .iter()
            .chain(&self.request)
            .map(|document| text(document))
            .collect()
    }
    /// Avanza el ejemplo: primero el lector pide; después la fuente decide.
    /// `decision` solo cuenta en el segundo paso.
    pub fn step(&mut self, clock: &dyn Clock, decision: Decision) -> Result<Step, DemoError> {
        match self.stage {
            Stage::Delivered => self.ask(clock),
            Stage::Requested => self.answer(clock, decision),
            Stage::Granted => Ok(Step::Idle),
        }
    }
    /// El lector pide el mensaje privado y la fuente ve lo que quedaría a la vista.
    fn ask(&mut self, clock: &dyn Clock) -> Result<Step, DemoError> {
        let requested = self.source.position_of(REQUESTED_MESSAGE);
        let request = self.viewer.make_request(requested)?;
        let preview = self.source.preview_request(&request, clock.now())?;
        self.request = Some(request);
        self.stage = Stage::Requested;
        Ok(Step::Asked {
            lines: self.source.span_with(preview.cumulative()),
        })
    }
    /// La fuente decide sobre la petición pendiente.
    fn answer(&mut self, clock: &dyn Clock, decision: Decision) -> Result<Step, DemoError> {
        let request = self.request.as_deref().ok_or(DemoError::NoRequest)?;
        let preview = self.source.preview_request(request, clock.now())?;
        let Some(grant) = self.source.decide(preview, decision, clock.now())? else {
            self.stage = Stage::Delivered;
            return Ok(Step::Denied);
        };
        self.viewer.incorporate(&grant.bytes)?;
        self.deliveries.push(grant.bytes);
        self.stage = Stage::Granted;
        Ok(Step::Granted)
    }
    /// Presenta al lector ficticio una copia que debe rechazar. Su lectura
    /// no cambia.
    pub fn check(&mut self, clock: &dyn Clock, forgery: Forgery) -> Result<(), DemoError> {
        if self.stage != Stage::Granted {
            return Err(DemoError::NotGranted);
        }
        let bytes = match forgery {
            Forgery::OtherReceipt => self.other_receipt(clock)?,
            Forgery::Tampered => {
                altered_copy(self.deliveries.last().ok_or(DemoError::NoDelivery)?)?
            }
        };
        let before = self.viewer.snapshot()?;
        let result = self.viewer.incorporate(&bytes);
        if result.is_ok() || *before != *self.viewer.snapshot()? {
            return Err(DemoError::VerifierAccepted);
        }
        Ok(())
    }
    /// Entrega inicial del mismo tramo para otro destinatario: otro recibo.
    fn other_receipt(&self, clock: &dyn Clock) -> Result<Vec<u8>, DemoError> {
        let mut other = SourceCase::new_v2(
            self.source.private_lines().to_vec(),
            "Otro destinatario ficticio".into(),
        )?;
        deliver(&mut other, clock)
    }
}
