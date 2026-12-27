//! Ejemplo ficticio en memoria: una fuente y un lector sintéticos que
//! recorren entrega, petición, ampliación y rechazo de copias alteradas.
//! No usa almacén ni archivos.
use super::ports::Clock;
use sealedlines_protocol::{
    Decision, Entropy, Error, FrozenLine, Requested, SourceCase, ViewerCase, VisibleLine,
    altered_copy, verify_initial,
};

/// Mensaje del tramo que se entrega al principio y mensaje que el lector pide
/// después, por su número de orden. Su posición en el recibo la decide la
/// emisión: [`Demo::script`].
const DELIVERED_MESSAGE: u16 = 3;
const REQUESTED_MESSAGE: u16 = 2;

/// Etapa del ejemplo.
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
    /// Palabra fija de la etapa para el diagnóstico.
    pub fn name(self) -> &'static str {
        match self {
            Self::Delivered => "delivered",
            Self::Requested => "requested",
            Self::Granted => "granted",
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

/// Por dónde va el ejemplo, con lo que cada paso necesita: la petición solo
/// existe como pendiente mientras espera la decisión de la fuente.
enum Progress {
    /// Entrega inicial hecha; el lector aún puede pedir.
    Delivered,
    /// El lector pidió: esta petición espera la decisión de la fuente.
    Requested(Asked),
    /// Ampliación incorporada: la que la fuente concedió. El ejemplo pide
    /// una sola vez.
    Granted(Vec<u8>),
}

/// Petición del lector ficticio: el sobre que el destinatario conserva y lo
/// que pide, que es lo que la fuente revisa.
#[derive(Clone)]
struct Asked {
    /// Bytes del sobre de la petición.
    envelope: Vec<u8>,
    /// Lo que pide.
    request: Requested,
}

/// Estado del ejemplo ficticio: una fuente y un lector sintéticos en memoria.
pub struct Demo {
    /// Entrega inicial: el ejemplo empieza con ella.
    initial: Vec<u8>,
    source: SourceCase,
    viewer: ViewerCase,
    progress: Progress,
    /// Última petición ya decidida, que el destinatario conserva.
    answered: Option<Vec<u8>>,
    /// Etiqueta del otro destinatario ficticio, para la copia con otro recibo.
    other_label: String,
}

/// Textos del ejemplo. Los redacta quien lo presenta, en el idioma de la
/// persona: la aplicación pone el guion (quién habla, qué se entrega y qué
/// se pide) y no escribe ninguna frase.
pub struct Wording {
    /// Etiqueta del destinatario ficticio.
    pub label: String,
    /// Etiqueta de otro destinatario ficticio, para la copia con otro recibo.
    pub other_label: String,
    /// Texto de cada mensaje de la conversación, en orden.
    pub texts: Vec<String>,
}

/// Quién dice cada mensaje de la conversación del guion, en orden.
const SPEAKERS: [&str; 3] = ["A", "A", "B"];

/// Conversación sintética del ejemplo: los textos que llegan, dichos por
/// quien marca el guion. Con otro número de mensajes no hay guion que
/// seguir: se rechaza como un borrador que no vale.
fn conversation(texts: Vec<String>) -> Result<Vec<FrozenLine>, Error> {
    if texts.len() != SPEAKERS.len() {
        return Err(Error::Draft);
    }
    Ok(SPEAKERS
        .into_iter()
        .zip(texts)
        .map(|(alias, text)| FrozenLine {
            alias: alias.into(),
            text,
        })
        .collect())
}

/// Lo que el ejemplo pide al sistema: la hora y el azar de sus emisiones.
pub struct Instruments<'a> {
    /// Reloj para las caducidades.
    pub clock: &'a dyn Clock,
    /// Fuente de azar para lo que se emite.
    pub entropy: &'a mut dyn Entropy,
}

/// Emite la entrega inicial de un mensaje del tramo para un destinatario.
fn deliver(source: &mut SourceCase, clock: &dyn Clock) -> Result<Vec<u8>, DemoError> {
    let delivered = source.position_of(DELIVERED_MESSAGE);
    let preview = source.preview_initial(&[delivered], clock.now())?;
    Ok(source.approve(preview, false, clock.now())?.bytes)
}

/// Un documento del ejemplo como texto para enseñarlo. Los documentos del
/// formato son JSON, que siempre es texto.
fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

impl Demo {
    /// Emite la conversación ficticia, con los textos de `wording`, y
    /// entrega un mensaje al lector ficticio.
    pub fn start(tools: &mut Instruments<'_>, wording: Wording) -> Result<Self, DemoError> {
        let Wording {
            label,
            other_label,
            texts,
        } = wording;
        let mut source = SourceCase::new_v2(conversation(texts)?, label, tools.entropy)?;
        let initial = deliver(&mut source, tools.clock)?;
        let viewer = ViewerCase::open(verify_initial(&initial)?);
        Ok(Self {
            initial,
            source,
            viewer,
            progress: Progress::Delivered,
            answered: None,
            other_label,
        })
    }
    /// Etapa en la que está el ejemplo.
    pub fn stage(&self) -> Stage {
        match self.progress {
            Progress::Delivered => Stage::Delivered,
            Progress::Requested(_) => Stage::Requested,
            Progress::Granted(_) => Stage::Granted,
        }
    }
    /// Entregas que la fuente ha emitido, en orden: la inicial y las
    /// ampliaciones.
    fn deliveries(&self) -> impl Iterator<Item = &Vec<u8>> {
        let grant = match &self.progress {
            Progress::Granted(grant) => Some(grant),
            Progress::Delivered | Progress::Requested(_) => None,
        };
        std::iter::once(&self.initial).chain(grant)
    }
    /// La petición del lector: la pendiente o, si no la hay, la última ya
    /// decidida.
    fn request(&self) -> Option<&Vec<u8>> {
        match &self.progress {
            Progress::Requested(asked) => Some(&asked.envelope),
            Progress::Delivered | Progress::Granted(_) => self.answered.as_ref(),
        }
    }
    /// Posiciones ya entregadas que la fuente ficticia tiene delante mientras
    /// decide; fuera de ese paso no hay nada que señalar.
    pub fn authorized(&self) -> Vec<u16> {
        if self.stage() == Stage::Requested {
            self.source.authorized()
        } else {
            Vec::new()
        }
    }
    /// Posición que el lector ficticio ha pedido, desde que la pide.
    pub fn proposed(&self) -> Vec<u16> {
        if self.stage() == Stage::Delivered {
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
    /// Todo lo que el destinatario ficticio conoce, como texto: las entregas
    /// y, si la hay, su petición.
    pub fn recipient_files(&self) -> Vec<String> {
        self.deliveries()
            .chain(self.request())
            .map(|document| text(document))
            .collect()
    }
    /// Avanza el ejemplo: primero el lector pide; después la fuente decide.
    /// `decision` solo cuenta en el segundo paso.
    pub fn step(
        &mut self,
        tools: &mut Instruments<'_>,
        decision: Decision,
    ) -> Result<Step, DemoError> {
        match &self.progress {
            Progress::Delivered => self.ask(tools),
            Progress::Requested(asked) => {
                let asked = asked.clone();
                self.answer(tools.clock, asked, decision)
            }
            Progress::Granted(_) => Ok(Step::Idle),
        }
    }
    /// El lector pide el mensaje privado y la fuente ve lo que quedaría a la vista.
    fn ask(&mut self, tools: &mut Instruments<'_>) -> Result<Step, DemoError> {
        let requested = self.source.position_of(REQUESTED_MESSAGE);
        let envelope = self.viewer.make_request(requested, tools.entropy)?;
        let request = self.viewer.requested(requested)?;
        let preview = self.source.preview_request(&request, tools.clock.now())?;
        self.progress = Progress::Requested(Asked { envelope, request });
        Ok(Step::Asked {
            lines: self.source.span_with(preview.cumulative()),
        })
    }
    /// La fuente decide sobre la petición pendiente. Si la fuente no puede
    /// aplicar la decisión (falta confirmar que todo quedará visible), la
    /// petición sigue pendiente y el paso se repite. Que el lector no
    /// incorpore lo que la fuente acaba de firmar sería un defecto interno:
    /// la fuente ya lo dio por entregado y el ejemplo no puede repetir el
    /// paso; solo queda empezarlo de nuevo.
    fn answer(
        &mut self,
        clock: &dyn Clock,
        asked: Asked,
        decision: Decision,
    ) -> Result<Step, DemoError> {
        let preview = self.source.preview_request(&asked.request, clock.now())?;
        let Decision::Approve { confirm_all } = decision else {
            self.source.deny(preview, clock.now())?;
            self.answered = Some(asked.envelope);
            self.progress = Progress::Delivered;
            return Ok(Step::Denied);
        };
        let grant = self.source.approve(preview, confirm_all, clock.now())?;
        self.viewer.incorporate(&grant.bytes)?;
        self.answered = Some(asked.envelope);
        self.progress = Progress::Granted(grant.bytes);
        Ok(Step::Granted)
    }
    /// Presenta al lector ficticio una copia que debe rechazar. Su lectura
    /// no cambia.
    pub fn check(
        &mut self,
        tools: &mut Instruments<'_>,
        forgery: Forgery,
    ) -> Result<(), DemoError> {
        let Progress::Granted(grant) = &self.progress else {
            return Err(DemoError::NotGranted);
        };
        let bytes = match forgery {
            Forgery::OtherReceipt => self.other_receipt(tools)?,
            Forgery::Tampered => altered_copy(grant)?,
        };
        self.present(&bytes)
    }
    /// Presenta `bytes` al lector ficticio como una copia que debe rechazar.
    /// Si los incorpora, o si ya los tenía y los da por buenos, el
    /// verificador aceptó lo que no debía.
    pub(crate) fn present(&mut self, bytes: &[u8]) -> Result<(), DemoError> {
        let before = self.viewer.snapshot()?;
        let refused = self.viewer.incorporate(bytes).is_err();
        refused_untouched(refused, &before, &self.viewer.snapshot()?)
    }
    /// Entrega inicial del mismo tramo para otro destinatario: otro recibo.
    fn other_receipt(&self, tools: &mut Instruments<'_>) -> Result<Vec<u8>, DemoError> {
        let mut other = SourceCase::new_v2(
            self.source.private_lines().to_vec(),
            self.other_label.clone(),
            tools.entropy,
        )?;
        deliver(&mut other, tools.clock)
    }
}

/// El lector rechazó la copia y su lectura es la de antes. Cualquier otra
/// cosa es que el verificador aceptó lo que no debía.
pub(crate) fn refused_untouched(
    refused: bool,
    before: &[u8],
    after: &[u8],
) -> Result<(), DemoError> {
    if refused && before == after {
        Ok(())
    } else {
        Err(DemoError::VerifierAccepted)
    }
}

/// Lo que las pruebas miran del ejemplo, con la característica `testing`.
#[cfg(feature = "testing")]
mod probe;
