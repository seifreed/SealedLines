//! Ejemplo ficticio en memoria: una fuente y un lector sintéticos que
//! recorren entrega, petición, ampliación y rechazo de copias alteradas.
use super::super::{
    LOG_TARGET,
    controller::Controller,
    failure::{
        DEMO_INTERNAL, DEMO_VERIFIER, Failure, UI_STATE, bad_delivery, demo_internal, fail, no_demo,
    },
    view::{Exposure, PreviewView, Screen, visible_lines},
};
use crate::{
    Document, FrozenLine, SourceCase, ViewerCase, read_compact, read_document, verify_initial,
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD as B64};

/// Etapas: entrega inicial hecha, petición pendiente de decisión, ampliación
/// incorporada.
const STAGE_DELIVERED: u8 = 0;
const STAGE_REQUESTED: u8 = 1;
const STAGE_GRANTED: u8 = 2;
/// Mensaje que se entrega al principio y mensaje que el lector pide después.
const DELIVERED_POSITION: u16 = 3;
const REQUESTED_POSITION: u16 = 2;
/// Parte de la presentación SD-JWT que lleva la primera revelación, parte de
/// un JWS compacto que lleva el contenido y campo de la revelación con la línea.
const FIRST_DISCLOSURE: usize = 1;
const COMPACT_PAYLOAD: usize = 1;
const DISCLOSURE_VALUE: usize = 2;

const NO_DELIVERY: &str = "Entrega ausente";
const NO_REQUEST: &str = "Petición ausente";

pub(in crate::desktop) struct Demo {
    pub(in crate::desktop) files: Vec<String>,
    source: SourceCase,
    pub(in crate::desktop) viewer: ViewerCase,
    request: Option<Vec<u8>>,
    stage: u8,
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
/// Pantalla del ejemplo con lo que el lector ficticio tiene a la vista.
fn viewer_screen(viewer: &ViewerCase, stage: u8) -> Screen {
    let lines = visible_lines(viewer);
    Screen::Demo {
        receipt_id: viewer.receipt_id().into(),
        exposure: Exposure::from_lines(&lines),
        files: None,
        stage,
        lines,
    }
}
fn check_kind(different_receipt: bool) -> &'static str {
    if different_receipt {
        "other_receipt"
    } else {
        "tampered"
    }
}

impl Demo {
    /// El lector pide el mensaje privado y la fuente ve lo que quedaría a la vista.
    fn ask(&mut self) -> Result<Screen, Failure> {
        self.request = Some(self.viewer.make_request(REQUESTED_POSITION)?);
        self.stage = STAGE_REQUESTED;
        let preview = self.source.preview_request(self.pending_request()?)?;
        let lines = PreviewView::of_source(&self.source, &preview, "grant").cumulative;
        Ok(Screen::Demo {
            receipt_id: self.viewer.receipt_id().into(),
            exposure: Exposure::from_lines(&lines),
            files: None,
            stage: STAGE_REQUESTED,
            lines,
        })
    }
    /// La fuente decide. Devuelve el mensaje de estado que corresponde.
    fn answer(&mut self, approve: bool) -> Result<&'static str, Failure> {
        let preview = self.source.preview_request(self.pending_request()?)?;
        let grant = self.source.decide(preview, approve, false)?;
        if let Some(grant) = grant {
            self.viewer.incorporate(&grant)?;
            self.files
                .push(String::from_utf8(grant).map_err(demo_internal)?);
            self.stage = STAGE_GRANTED;
            Ok("La ampliación conserva el mismo recibo inicial. Solo se añade 02")
        } else {
            self.stage = STAGE_DELIVERED;
            Ok(
                "Decisión local de la fuente: no se ha creado ninguna respuesta. El mensaje 02 sigue privado",
            )
        }
    }
    fn pending_request(&self) -> Result<&[u8], Failure> {
        self.request
            .as_deref()
            .ok_or_else(|| fail(DEMO_INTERNAL, NO_REQUEST))
    }
    /// Entrega inicial del mismo tramo para otro destinatario: otro recibo.
    fn other_receipt(&self) -> Result<Vec<u8>, Failure> {
        let mut other = SourceCase::new(
            self.source.private_lines().to_vec(),
            "Otro destinatario ficticio".into(),
        )?;
        other
            .decide(other.preview_initial(&[DELIVERED_POSITION])?, true, false)?
            .ok_or_else(|| fail(DEMO_INTERNAL, NO_DELIVERY))
    }
    /// La última entrega con el texto divulgado cambiado, sin volver a firmar
    /// la copia sintética.
    fn tampered_copy(&self) -> Result<Vec<u8>, Failure> {
        let mut envelope = read_document(
            Document::Envelope,
            self.files
                .last()
                .ok_or_else(|| fail(DEMO_INTERNAL, NO_DELIVERY))?
                .as_bytes(),
        )?;
        let delivery = envelope["delivery"].as_str().ok_or_else(bad_delivery)?;
        let (_, payload) = read_compact(delivery)?;
        let mut payload = read_document(Document::Delivery, &payload)?;
        let mut parts: Vec<String> = payload["presentation"]
            .as_str()
            .ok_or_else(|| fail(DEMO_INTERNAL, "Presentación inválida"))?
            .split('~')
            .map(str::to_owned)
            .collect();
        let mut disclosure: serde_json::Value = serde_json::from_slice(
            &B64.decode(&parts[FIRST_DISCLOSURE])
                .map_err(demo_internal)?,
        )
        .map_err(demo_internal)?;
        disclosure[DISCLOSURE_VALUE]["text"] = "Texto ficticio cambiado después de firmar".into();
        parts[FIRST_DISCLOSURE] =
            B64.encode(serde_json::to_vec(&disclosure).map_err(demo_internal)?);
        payload["presentation"] = parts.join("~").into();
        let mut compact: Vec<String> = delivery.split('.').map(str::to_owned).collect();
        compact[COMPACT_PAYLOAD] = B64.encode(serde_json::to_vec(&payload).map_err(demo_internal)?);
        envelope["delivery"] = compact.join(".").into();
        serde_json::to_vec(&envelope).map_err(demo_internal)
    }
}

impl Controller {
    pub(in crate::desktop) fn demo(&mut self) -> Result<(), Failure> {
        self.lock();
        self.session.mode = None;
        let mut source = SourceCase::new(conversation(), "Ejemplo ficticio".into())?;
        let initial = source
            .decide(source.preview_initial(&[DELIVERED_POSITION])?, true, false)?
            .ok_or_else(|| fail(DEMO_INTERNAL, "No se pudo crear el ejemplo"))?;
        let viewer = ViewerCase::open(verify_initial(&initial)?)?;
        self.display.screen = viewer_screen(&viewer, STAGE_DELIVERED);
        self.demo = Some(Demo {
            files: vec![String::from_utf8(initial).map_err(demo_internal)?],
            source,
            viewer,
            request: None,
            stage: STAGE_DELIVERED,
        });
        self.display.message = "Conversación ficticia en memoria. No se guarda ni exporta".into();
        tracing::info!(
            target: LOG_TARGET,
            event_name = "demo.started",
            "Demostración ficticia iniciada en memoria"
        );
        Ok(())
    }
    pub(in crate::desktop) fn demo_recipient(&mut self) -> Result<(), Failure> {
        let demo = self.demo.as_ref().ok_or_else(no_demo)?;
        let Screen::Demo { files, .. } = &mut self.display.screen else {
            return Err(no_demo());
        };
        let mut known = demo.files.clone();
        if let Some(request) = &demo.request {
            known.push(String::from_utf8(request.clone()).map_err(demo_internal)?);
        }
        tracing::debug!(
            target: LOG_TARGET,
            event_name = "demo.recipient",
            count = known.len(),
            "Archivos del destinatario ficticio mostrados"
        );
        *files = Some(known);
        Ok(())
    }
    pub(in crate::desktop) fn demo_check(
        &mut self,
        different_receipt: bool,
    ) -> Result<(), Failure> {
        let demo = self.demo.as_mut().ok_or_else(no_demo)?;
        if demo.stage != STAGE_GRANTED {
            return Err(fail(UI_STATE, "Autoriza primero el contexto ficticio"));
        }
        let bytes = if different_receipt {
            demo.other_receipt()?
        } else {
            demo.tampered_copy()?
        };
        let before = demo.viewer.snapshot()?;
        let result = demo.viewer.incorporate(&bytes);
        if result.is_ok() || *before != *demo.viewer.snapshot()? {
            tracing::error!(
                target: LOG_TARGET,
                event_name = "demo.verifier_accepted_tampered",
                kind = check_kind(different_receipt),
                "El verificador aceptó una copia que debía rechazar"
            );
            return Err(fail(
                DEMO_VERIFIER,
                "El ensayo no ha conservado la lectura válida",
            ));
        }
        self.display.message = if different_receipt {
            "El verificador rechazó el otro recibo. Se conserva la última lectura válida y su referencia"
        } else {
            "El verificador rechazó la copia modificada. Se conserva la última lectura válida. Los cambios anteriores a la primera firma quedan fuera de esta comprobación"
        }.into();
        tracing::debug!(
            target: LOG_TARGET,
            event_name = "demo.check",
            kind = check_kind(different_receipt),
            result = "rejected",
            "El verificador rechazó la copia de ensayo"
        );
        if let Screen::Demo { files, .. } = &mut self.display.screen {
            *files = None;
        }
        Ok(())
    }
    pub(in crate::desktop) fn demo_step(&mut self, approve: bool) -> Result<(), Failure> {
        let demo = self.demo.as_mut().ok_or_else(no_demo)?;
        if demo.stage == STAGE_DELIVERED {
            self.display.screen = demo.ask()?;
        } else if demo.stage == STAGE_REQUESTED {
            self.display.message = demo.answer(approve)?.into();
            self.display.screen = viewer_screen(&demo.viewer, demo.stage);
        }
        tracing::debug!(
            target: LOG_TARGET,
            event_name = "demo.step",
            stage = demo.stage,
            approve,
            "Paso del ejemplo ficticio"
        );
        Ok(())
    }
}
