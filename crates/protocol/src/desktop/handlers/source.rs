//! Fuente: vista previa de la entrega inicial, emisión, decisión sobre una
//! petición y nuevo destinatario para un tramo ya emitido.
use super::super::{
    LOG_TARGET,
    action::DesktopMode,
    controller::{Controller, Dialogs},
    failure::{Failure, UI_EXCHANGE_KIND, UI_STATE, UI_TICKET, bad_reference, fail},
    session::Pending,
    view::{PreviewView, Screen, private_lines},
};
use super::{KIND_REQUEST, output};
use crate::{
    SourceCase,
    app::{self, ExportResult},
};
use serde_json::Value;

impl Controller {
    pub(in crate::desktop) fn preview_initial(
        &mut self,
        label: String,
        slots: &[u16],
    ) -> Result<(), Failure> {
        self.role(DesktopMode::Source)?;
        self.focus.ticket = None;
        let source = SourceCase::new(
            self.drafting
                .draft
                .as_ref()
                .ok_or_else(|| fail(UI_STATE, "Prepara un tramo"))?
                .clone(),
            label,
        )?;
        let preview = source.preview_initial(slots)?;
        let view = PreviewView::of_source(&source, &preview, "initial");
        self.show_ticket(
            Pending::Initial {
                source: Box::new(source),
                preview,
            },
            view,
        );
        Ok(())
    }
    pub(in crate::desktop) fn commit(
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
                app::commit_initial(self.vault()?, *source, preview, output, confirm_all)?
            }
            Pending::Retry { id, operation } => {
                app::retry_export(self.vault()?, &id, &operation, output)?
            }
            _ => return Err(fail(UI_TICKET, "La vista no corresponde a esta decisión")),
        };
        self.finish_export(result)
    }
    pub(in crate::desktop) fn decide(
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
        let result = app::decide_request(
            self.vault()?,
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
    pub(in crate::desktop) fn share_again(&mut self) -> Result<(), Failure> {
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
    pub(super) fn open_request(
        &mut self,
        envelope: &Value,
        kind: &str,
        bytes: &[u8],
    ) -> Result<(), Failure> {
        self.role(DesktopMode::Source)?;
        if kind != KIND_REQUEST {
            return Err(fail(
                UI_EXCHANGE_KIND,
                "En este modo solo se abren peticiones",
            ));
        }
        let id = envelope["receiptId"]
            .as_str()
            .ok_or_else(bad_reference)?
            .to_owned();
        let source = self.vault()?.load_source(&id)?;
        let preview = source.preview_request(bytes)?;
        let view = PreviewView::of_source(&source, &preview, "grant");
        self.focus.current = Some(id.clone());
        self.show_ticket(Pending::Grant { id, preview }, view);
        Ok(())
    }
}
