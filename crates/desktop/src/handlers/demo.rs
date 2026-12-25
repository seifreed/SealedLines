//! Ejemplo ficticio: proyecta en pantalla los pasos del caso de uso, que
//! vive en memoria y no usa el almacén.
use super::super::{
    LOG_TARGET,
    controller::{Adapters, Controller},
    failure::{Failure, no_demo},
    view::{Exposure, Line, Notice, Screen, shown_lines, visible_lines},
};
use sealedlines_app::demo::{Demo, DemoError, Forgery, Instruments, Step, Wording};
use sealedlines_protocol::Decision;

/// Pantalla del ejemplo con las líneas dadas y lo que el propio ejemplo
/// señala en ellas. `span` es el tramo de la fuente con lo que queda, o
/// quedaría, a la vista: el recuento de exposición cuenta sus mensajes.
fn screen(demo: &Demo, lines: Vec<Line>, span: &[Line]) -> Screen {
    Screen::Demo {
        receipt_id: demo.viewer().receipt_id().into(),
        exposure: Exposure::from_lines(span),
        files: None,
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

/// Lo que el ejemplo pide al sistema, de los adaptadores del controlador.
fn instruments(adapters: &mut Adapters) -> Instruments<'_> {
    Instruments {
        clock: &*adapters.clock,
        entropy: &mut *adapters.entropy,
    }
}

impl Controller {
    pub(super) fn demo(&mut self, wording: Wording) -> Result<(), Failure> {
        // El ejemplo no pertenece a ningún modo: si no arranca, la pantalla
        // que queda es la de inicio, sin modo.
        self.start_over(None);
        let demo = Demo::start(&mut instruments(&mut self.adapters), wording)?;
        self.display.screen = viewer_screen(&demo);
        self.demo = Some(demo);
        // Si abrir el ejemplo cerró un almacén, el aviso que queda es el del
        // cierre, que dice también que los borradores se han descartado: el
        // del ejemplo no puede taparlo.
        self.display.notice = self.display.notice.or(Some(Notice::DemoStarted));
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
        let known = demo.recipient_files();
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
        if let Err(error) = demo.check(&mut instruments(&mut self.adapters), forgery) {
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
        self.display.notice = Some(match forgery {
            Forgery::OtherReceipt => Notice::DemoOtherReceipt,
            Forgery::Tampered => Notice::DemoTampered,
        });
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
        match demo.step(&mut instruments(&mut self.adapters), decision)? {
            Step::Asked { lines } => {
                let lines = shown_lines(lines);
                self.display.screen = screen(demo, lines.clone(), &lines);
            }
            Step::Granted => {
                self.display.notice = Some(Notice::DemoGranted {
                    position: demo.script().requested,
                });
                self.display.screen = viewer_screen(demo);
            }
            Step::Denied => {
                self.display.notice = Some(Notice::DemoDenied {
                    position: demo.script().requested,
                });
                self.display.screen = viewer_screen(demo);
            }
            Step::Idle => {}
        }
        tracing::debug!(
            target: LOG_TARGET,
            event_name = "demo.step",
            stage = demo.stage().name(),
            approve = decision != Decision::Deny,
            "Paso del ejemplo ficticio"
        );
        Ok(())
    }
}
