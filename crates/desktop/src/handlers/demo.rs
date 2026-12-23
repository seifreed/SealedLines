//! Ejemplo ficticio: proyecta en pantalla los pasos del caso de uso, que
//! vive en memoria y no usa el almacén.
use super::super::{
    LOG_TARGET,
    controller::Controller,
    failure::{Failure, no_demo},
    view::{Exposure, Line, Screen, shown_lines, visible_lines},
};
use sealedlines_app::demo::{Demo, DemoError, Forgery, Step};
use sealedlines_protocol::Decision;

/// Pantalla del ejemplo con las líneas dadas y lo que el propio ejemplo
/// señala en ellas. `span` es el tramo de la fuente con lo que queda, o
/// quedaría, a la vista: el recuento de exposición cuenta sus mensajes.
fn screen(demo: &Demo, lines: Vec<Line>, span: &[Line]) -> Screen {
    Screen::Demo {
        receipt_id: demo.viewer().receipt_id().into(),
        exposure: Exposure::from_lines(span),
        files: None,
        stage: demo.stage().number(),
        phase: demo.stage().into(),
        script: demo.script().into(),
        lines,
        authorized: demo.authorized(),
        proposed: demo.proposed(),
    }
}
/// Pantalla del ejemplo con lo que el lector ficticio tiene a la vista.
fn viewer_screen(demo: &Demo) -> Screen {
    let span = shown_lines(demo.delivered_span());
    screen(demo, visible_lines(demo.viewer()), &span)
}

impl Controller {
    pub(super) fn demo(&mut self) -> Result<(), Failure> {
        self.lock();
        self.session.mode = None;
        let demo = Demo::start(&*self.adapters.clock)?;
        self.display.screen = viewer_screen(&demo);
        self.demo = Some(demo);
        self.display.message = "Conversación ficticia en memoria. No se guarda ni exporta".into();
        tracing::info!(
            target: LOG_TARGET,
            event_name = "demo.started",
            "Demostración ficticia iniciada en memoria"
        );
        Ok(())
    }
    pub(super) fn demo_recipient(&mut self) -> Result<(), Failure> {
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
    pub(super) fn demo_check(&mut self, forgery: Forgery) -> Result<(), Failure> {
        let demo = self.demo.as_mut().ok_or_else(no_demo)?;
        if let Err(error) = demo.check(&*self.adapters.clock, forgery) {
            if error == DemoError::VerifierAccepted {
                tracing::error!(
                    target: LOG_TARGET,
                    event_name = "demo.verifier_accepted_tampered",
                    kind = forgery.name(),
                    "El verificador aceptó una copia que debía rechazar"
                );
            }
            return Err(error.into());
        }
        self.display.message = match forgery {
            Forgery::OtherReceipt => "El verificador rechazó el otro recibo. Se conserva la última lectura válida y su referencia",
            Forgery::Tampered => "El verificador rechazó la copia modificada. Se conserva la última lectura válida. Los cambios anteriores a la primera firma quedan fuera de esta comprobación",
        }.into();
        tracing::debug!(
            target: LOG_TARGET,
            event_name = "demo.check",
            kind = forgery.name(),
            result = "rejected",
            "El verificador rechazó la copia de ensayo"
        );
        if let Screen::Demo { files, .. } = &mut self.display.screen {
            *files = None;
        }
        Ok(())
    }
    pub(super) fn demo_step(&mut self, decision: Decision) -> Result<(), Failure> {
        let demo = self.demo.as_mut().ok_or_else(no_demo)?;
        match demo.step(&*self.adapters.clock, decision)? {
            Step::Asked { lines } => {
                let lines = shown_lines(lines);
                self.display.screen = screen(demo, lines.clone(), &lines);
            }
            Step::Granted => {
                self.display.message = format!(
                    "La ampliación conserva el mismo recibo inicial. Solo se añade {:02}",
                    demo.script().requested
                );
                self.display.screen = viewer_screen(demo);
            }
            Step::Denied => {
                self.display.message = format!(
                    "Decisión local de la fuente: no se ha creado ninguna respuesta. El mensaje {:02} sigue privado",
                    demo.script().requested
                );
                self.display.screen = viewer_screen(demo);
            }
            Step::Idle => {}
        }
        tracing::debug!(
            target: LOG_TARGET,
            event_name = "demo.step",
            stage = demo.stage().number(),
            approve = decision != Decision::Deny,
            "Paso del ejemplo ficticio"
        );
        Ok(())
    }
}
