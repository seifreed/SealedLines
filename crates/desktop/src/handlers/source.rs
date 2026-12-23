//! Fuente: vista previa de la entrega inicial, emisión, decisión sobre una
//! petición y nuevo destinatario para un tramo ya emitido.
use super::super::{
    LOG_TARGET,
    action::DesktopMode,
    controller::{Controller, Dialogs},
    failure::{Failure, UI_INPUT, UI_STATE, UI_TICKET, fail},
    session::Pending,
    view::{PreviewView, Purpose, Screen, private_lines},
};
use super::output;
use sealedlines_app::{self as app, ExportResult, import::Incoming};
use sealedlines_protocol::Error;

impl Controller {
    pub(crate) fn preview_initial(&mut self, label: String, slots: &[u16]) -> Result<(), Failure> {
        self.role(DesktopMode::Source)?;
        self.focus.ticket = None;
        let draft = self
            .drafting
            .draft
            .as_ref()
            .ok_or_else(|| fail(UI_STATE, "Prepara un tramo"))?
            .clone();
        // El borrador llega tal cual lo dejó la persona, sin que la interfaz
        // lo valide: si el dominio lo rechaza, aquí se dice qué revisar.
        let (source, preview) =
            app::initial::preview_initial(&*self.adapters.clock, draft, label, slots).map_err(
                |error| match error {
                    Error::Profile => fail(
                        UI_INPUT,
                        "Revisa la etiqueta del destinatario y elige al menos un mensaje",
                    ),
                    other => other.into(),
                },
            )?;
        let view = PreviewView::of_source(&source, &preview, Purpose::Initial);
        self.show_ticket(
            Pending::Initial {
                source: Box::new(source),
                preview,
            },
            view,
        );
        Ok(())
    }
    pub(crate) fn commit(
        &mut self,
        preview_id: &str,
        confirm_all: bool,
        codes: bool,
        dialogs: &dyn Dialogs,
    ) -> Result<(), Failure> {
        self.vault()?;
        let path = if codes {
            None
        } else {
            dialogs.save("entrega.slines")
        };
        self.vault()?;
        let output = output(codes, &path);
        let pending = self.ticket(preview_id)?;
        let result = match pending {
            Pending::Initial { source, preview } => {
                self.role(DesktopMode::Source)?;
                app::initial::commit_initial(
                    &mut self.exchange()?,
                    *source,
                    preview,
                    output,
                    confirm_all,
                )?
            }
            Pending::Retry { id, operation } => {
                app::retry::retry_export(&mut self.exchange()?, &id, &operation, output)?
            }
            _ => return Err(fail(UI_TICKET, "La vista no corresponde a esta decisión")),
        };
        self.finish_export(result)
    }
    pub(crate) fn decide(
        &mut self,
        preview_id: &str,
        approve: bool,
        confirm_all: bool,
        codes: bool,
        dialogs: &dyn Dialogs,
    ) -> Result<(), Failure> {
        self.role(DesktopMode::Source)?;
        let path = if approve && !codes {
            dialogs.save("ampliacion.slines")
        } else {
            None
        };
        self.vault()?;
        let Pending::Grant { id, preview } = self.ticket(preview_id)? else {
            return Err(fail(UI_TICKET, "Revisa la petición"));
        };
        let result = app::grant::decide_request(
            &mut self.exchange()?,
            &id,
            preview,
            approve,
            output(codes, &path),
            confirm_all,
        )?;
        // Guardado cancelado: no hay decisión que anotar.
        if result != ExportResult::Cancelled {
            tracing::info!(
                target: LOG_TARGET,
                event_name = "consent.decided",
                approve,
                "Decisión de la fuente sobre la petición registrada"
            );
        }
        self.finish_export(result)
    }
    pub(crate) fn share_again(&mut self) -> Result<(), Failure> {
        self.role(DesktopMode::Source)?;
        let id = self.id()?;
        let rows = self.vault()?.load_source(&id)?.private_lines().to_vec();
        self.drafting.draft = Some(rows.clone());
        self.focus.ticket = None;
        self.display.screen = Screen::Draft {
            lines: private_lines(&rows),
        };
        Ok(())
    }
    /// Archivo de intercambio abierto en modo fuente: solo vale una petición.
    pub(super) fn open_request(&mut self, incoming: &Incoming) -> Result<(), Failure> {
        self.role(DesktopMode::Source)?;
        let ports = self.exchange()?;
        let opened = app::grant::preview_request(&*ports.store, ports.clock, incoming)?;
        let view = PreviewView::of_source(&opened.source, &opened.preview, Purpose::Grant);
        self.focus.current = Some(opened.receipt_id.clone());
        self.show_ticket(
            Pending::Grant {
                id: opened.receipt_id,
                preview: opened.preview,
            },
            view,
        );
        Ok(())
    }
}
