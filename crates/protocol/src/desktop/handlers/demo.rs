//! Ejemplo ficticio: proyecta en pantalla los pasos del caso de uso, que
//! vive en memoria y no usa el almacén.
use super::super::{
    LOG_TARGET,
    controller::Controller,
    failure::{Failure, no_demo},
    view::{Exposure, Screen, reveal, visible_lines},
};
use crate::{
    ViewerCase,
    app::demo::{Demo, DemoError, Stage, Step},
};

/// Pantalla del ejemplo con lo que el lector ficticio tiene a la vista.
fn viewer_screen(viewer: &ViewerCase, stage: Stage) -> Screen {
    let lines = visible_lines(viewer);
    Screen::Demo {
        receipt_id: viewer.receipt_id().into(),
        exposure: Exposure::from_lines(&lines),
        files: None,
        stage: stage.number(),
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

impl Controller {
    pub(in crate::desktop) fn demo(&mut self) -> Result<(), Failure> {
        self.lock();
        self.session.mode = None;
        let demo = Demo::start(&*self.adapters.clock)?;
        self.display.screen = viewer_screen(demo.viewer(), demo.stage());
        self.demo = Some(demo);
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
        let known = demo.recipient_files()?;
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
        if let Err(error) = demo.check(&*self.adapters.clock, different_receipt) {
            if error == DemoError::VerifierAccepted {
                tracing::error!(
                    target: LOG_TARGET,
                    event_name = "demo.verifier_accepted_tampered",
                    kind = check_kind(different_receipt),
                    "El verificador aceptó una copia que debía rechazar"
                );
            }
            return Err(error.into());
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
        match demo.step(&*self.adapters.clock, approve)? {
            Step::Asked { lines, visible } => {
                let lines = reveal(&lines, |position| visible.contains(&position));
                self.display.screen = Screen::Demo {
                    receipt_id: demo.viewer().receipt_id().into(),
                    exposure: Exposure::from_lines(&lines),
                    files: None,
                    stage: demo.stage().number(),
                    lines,
                };
            }
            Step::Answered { granted } => {
                self.display.message = if granted {
                    "La ampliación conserva el mismo recibo inicial. Solo se añade 02"
                } else {
                    "Decisión local de la fuente: no se ha creado ninguna respuesta. El mensaje 02 sigue privado"
                }
                .into();
                self.display.screen = viewer_screen(demo.viewer(), demo.stage());
            }
            Step::Idle => {}
        }
        tracing::debug!(
            target: LOG_TARGET,
            event_name = "demo.step",
            stage = demo.stage().number(),
            approve,
            "Paso del ejemplo ficticio"
        );
        Ok(())
    }
}
