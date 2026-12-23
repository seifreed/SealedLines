//! Ejemplo ficticio en memoria: una fuente y un lector sintéticos que
//! recorren entrega, petición, ampliación y rechazo de copias alteradas.
//! No usa almacén ni archivos.
use super::ports::Clock;
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD as B64};
use sealedlines_protocol::{
    Document, Error, FrozenLine, SourceCase, ViewerCase, read_compact, read_document,
    verify_initial,
};

/// Mensaje que se entrega al principio y mensaje que el lector pide después.
const DELIVERED_POSITION: u16 = 3;
const REQUESTED_POSITION: u16 = 2;
/// Parte de la presentación SD-JWT que lleva la primera revelación, parte de
/// un JWS compacto que lleva el contenido y campo de la revelación con la línea.
const FIRST_DISCLOSURE: usize = 1;
const COMPACT_PAYLOAD: usize = 1;
const DISCLOSURE_VALUE: usize = 2;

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

/// Fallo del ejemplo ficticio.
#[derive(Debug, PartialEq, Eq)]
pub enum DemoError {
    Protocol(Error),
    /// Fallo interno, con un texto fijo o el de una biblioteca ajena.
    Internal(String),
    /// Falta una parte de la copia que se iba a alterar.
    Delivery,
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
fn internal(error: impl std::fmt::Display) -> DemoError {
    DemoError::Internal(error.to_string())
}

/// Lo que ocurrió al avanzar un paso del ejemplo.
pub enum Step {
    /// El lector pidió el mensaje privado: el tramo de la fuente y las
    /// posiciones que quedarían a la vista si lo concede.
    Asked {
        lines: Vec<FrozenLine>,
        visible: Vec<u16>,
    },
    /// La fuente decidió sobre la petición.
    Answered { granted: bool },
    /// El ejemplo ya terminó: no hay nada que avanzar.
    Idle,
}

/// Estado del ejemplo ficticio: una fuente y un lector sintéticos en memoria.
pub struct Demo {
    files: Vec<String>,
    source: SourceCase,
    viewer: ViewerCase,
    request: Option<Vec<u8>>,
    stage: Stage,
}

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

impl Demo {
    /// Emite la conversación ficticia y entrega un mensaje al lector ficticio.
    pub fn start(clock: &dyn Clock) -> Result<Self, DemoError> {
        let mut source = SourceCase::new(conversation(), "Ejemplo ficticio".into())?;
        let preview = source.preview_initial_at(&[DELIVERED_POSITION], clock.now())?;
        let initial = source
            .decide_at(preview, true, false, clock.now())?
            .ok_or_else(|| internal("No se pudo crear el ejemplo"))?;
        let viewer = ViewerCase::open(verify_initial(&initial)?)?;
        Ok(Self {
            files: vec![String::from_utf8(initial).map_err(internal)?],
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
            vec![REQUESTED_POSITION]
        }
    }
    /// Expediente del lector ficticio.
    pub fn viewer(&self) -> &ViewerCase {
        &self.viewer
    }
    /// Entregas que la fuente ficticia ha emitido, como texto.
    pub fn files(&self) -> &[String] {
        &self.files
    }
    /// Todo lo que el destinatario ficticio conoce: las entregas y, si la
    /// hay, su petición.
    pub fn recipient_files(&self) -> Result<Vec<String>, DemoError> {
        let mut known = self.files.clone();
        if let Some(request) = &self.request {
            known.push(String::from_utf8(request.clone()).map_err(internal)?);
        }
        Ok(known)
    }
    /// Avanza el ejemplo: primero el lector pide; después la fuente decide.
    pub fn step(&mut self, clock: &dyn Clock, approve: bool) -> Result<Step, DemoError> {
        match self.stage {
            Stage::Delivered => self.ask(clock),
            Stage::Requested => self.answer(clock, approve),
            Stage::Granted => Ok(Step::Idle),
        }
    }
    /// El lector pide el mensaje privado y la fuente ve lo que quedaría a la vista.
    fn ask(&mut self, clock: &dyn Clock) -> Result<Step, DemoError> {
        self.request = Some(self.viewer.make_request(REQUESTED_POSITION)?);
        self.stage = Stage::Requested;
        let preview = self
            .source
            .preview_request_at(self.pending_request()?, clock.now())?;
        Ok(Step::Asked {
            lines: self.source.private_lines().to_vec(),
            visible: preview.cumulative().to_vec(),
        })
    }
    /// La fuente decide sobre la petición pendiente.
    fn answer(&mut self, clock: &dyn Clock, approve: bool) -> Result<Step, DemoError> {
        let preview = self
            .source
            .preview_request_at(self.pending_request()?, clock.now())?;
        let grant = self
            .source
            .decide_at(preview, approve, false, clock.now())?;
        if let Some(grant) = grant {
            self.viewer.incorporate(&grant)?;
            self.files.push(String::from_utf8(grant).map_err(internal)?);
            self.stage = Stage::Granted;
            Ok(Step::Answered { granted: true })
        } else {
            self.stage = Stage::Delivered;
            Ok(Step::Answered { granted: false })
        }
    }
    fn pending_request(&self) -> Result<&[u8], DemoError> {
        self.request
            .as_deref()
            .ok_or_else(|| internal("Petición ausente"))
    }
    /// Presenta al lector ficticio una copia que debe rechazar: otro recibo
    /// del mismo tramo o la última entrega alterada. Su lectura no cambia.
    pub fn check(&mut self, clock: &dyn Clock, different_receipt: bool) -> Result<(), DemoError> {
        if self.stage != Stage::Granted {
            return Err(DemoError::NotGranted);
        }
        let bytes = if different_receipt {
            self.other_receipt(clock)?
        } else {
            self.tampered_copy()?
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
        let mut other = SourceCase::new(
            self.source.private_lines().to_vec(),
            "Otro destinatario ficticio".into(),
        )?;
        let preview = other.preview_initial_at(&[DELIVERED_POSITION], clock.now())?;
        other
            .decide_at(preview, true, false, clock.now())?
            .ok_or_else(|| internal("Entrega ausente"))
    }
    /// La última entrega con el texto divulgado cambiado, sin volver a firmar
    /// la copia sintética.
    fn tampered_copy(&self) -> Result<Vec<u8>, DemoError> {
        let last = self
            .files
            .last()
            .ok_or_else(|| internal("Entrega ausente"))?;
        let mut envelope = read_document(Document::Envelope, last.as_bytes())?;
        let delivery = envelope["delivery"].as_str().ok_or(DemoError::Delivery)?;
        let (_, payload) = read_compact(delivery)?;
        let mut payload = read_document(Document::Delivery, &payload)?;
        let presentation = payload["presentation"]
            .as_str()
            .ok_or_else(|| internal("Presentación inválida"))?;
        payload["presentation"] = tampered_presentation(presentation)?.into();
        let mut compact: Vec<String> = delivery.split('.').map(str::to_owned).collect();
        let slot = compact
            .get_mut(COMPACT_PAYLOAD)
            .ok_or(DemoError::Delivery)?;
        *slot = B64.encode(serde_json::to_vec(&payload).map_err(internal)?);
        envelope["delivery"] = compact.join(".").into();
        serde_json::to_vec(&envelope).map_err(internal)
    }
}

/// La presentación con el texto de su primera revelación cambiado.
fn tampered_presentation(presentation: &str) -> Result<String, DemoError> {
    let mut parts: Vec<String> = presentation.split('~').map(str::to_owned).collect();
    let first = parts
        .get_mut(FIRST_DISCLOSURE)
        .ok_or_else(|| internal("Presentación inválida"))?;
    let mut disclosure: serde_json::Value =
        serde_json::from_slice(&B64.decode(first.as_bytes()).map_err(internal)?)
            .map_err(internal)?;
    disclosure[DISCLOSURE_VALUE]["text"] = "Texto ficticio cambiado después de firmar".into();
    *first = B64.encode(serde_json::to_vec(&disclosure).map_err(internal)?);
    Ok(parts.join("~"))
}
