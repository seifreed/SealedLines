//! Fuente: vista previa de la entrega inicial, emisión, decisión sobre una
//! petición y nuevo destinatario para un tramo ya emitido.
use super::super::{
    LOG_TARGET,
    action::{
        DesktopMode, Medium,
        payload::{Commit, Decide},
    },
    controller::{Controller, Dialogs},
    failure::{Failure, UI_INPUT, UI_STATE, UI_TICKET, fail},
    session::Pending,
    view::{PreviewView, Purpose},
};
use super::output;
use sealedlines_app::{self as app, ExportResult, import::Incoming};
use sealedlines_protocol::{Decision, Error};

impl Controller {
    pub(super) fn preview_initial(&mut self, label: String, slots: &[u16]) -> Result<(), Failure> {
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
    pub(super) fn commit(&mut self, commit: &Commit, dialogs: &dyn Dialogs) -> Result<(), Failure> {
        self.vault()?;
        let medium = commit.medium();
        let path = match medium {
            Medium::Codes => None,
            Medium::File => dialogs.save("entrega.slines"),
        };
        self.vault()?;
        let output = output(medium, &path);
        let pending = self.ticket(&commit.preview_id)?;
        let result = match pending {
            Pending::Initial { source, preview } => {
                self.role(DesktopMode::Source)?;
                app::initial::commit_initial(
                    &mut self.exchange()?,
                    *source,
                    preview,
                    output,
                    commit.confirm_all,
                )?
            }
            Pending::Retry { id, operation_id } => {
                app::retry::retry_export(&mut self.exchange()?, &id, &operation_id, output)?
            }
            _ => return Err(fail(UI_TICKET, "La vista no corresponde a esta decisión")),
        };
        self.finish_export(result)
    }
    pub(super) fn decide(&mut self, decide: &Decide, dialogs: &dyn Dialogs) -> Result<(), Failure> {
        self.role(DesktopMode::Source)?;
        let (decision, medium) = (decide.decision(), decide.medium());
        let approve = decision != Decision::Deny;
        // Solo una concesión que sale como archivo necesita una ruta.
        let path = if approve && medium == Medium::File {
            dialogs.save("ampliacion.slines")
        } else {
            None
        };
        self.vault()?;
        let Pending::Grant { id, preview } = self.ticket(&decide.preview_id)? else {
            return Err(fail(UI_TICKET, "Revisa la petición"));
        };
        let result = app::grant::decide_request(
            &mut self.exchange()?,
            &id,
            preview,
            decision,
            output(medium, &path),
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
