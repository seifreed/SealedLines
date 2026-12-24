//! Fuente: vista previa de la entrega inicial, emisión, decisión sobre una
//! petición y nuevo destinatario para un tramo ya emitido.
use super::super::{
    LOG_TARGET,
    action::{
        DesktopMode, Medium,
        payload::{Commit, Decide},
    },
    controller::{Controller, Dialogs},
    failure::{Failure, UI_TICKET, fail},
    session::Pending,
    session::any_exchange,
    view::{PreviewView, Purpose, Refusal},
};
use super::output;
use sealedlines_app::{self as app, ExportResult, grant::RequestPreview};
use sealedlines_protocol::Decision;

impl Controller {
    pub(super) fn preview_initial(&mut self, label: String, slots: &[u16]) -> Result<(), Failure> {
        self.role(DesktopMode::Source)?;
        self.focus.ticket.withdraw();
        let draft = self.drafting.draft()?.to_vec();
        // El borrador llega tal cual lo dejó la persona, sin que la interfaz
        // lo valide: si el dominio lo rechaza, su motivo dice qué revisar.
        let (source, preview) = app::initial::preview_initial(
            &*self.adapters.clock,
            &mut *self.adapters.entropy,
            draft,
            label,
            slots,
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
        self.require_open()?;
        // Antes de preguntar dónde guardar: la vista debe valer y ser de
        // las que se emiten. Una que no lo es queda gastada.
        match self.ticket_purpose(&commit.preview_id)? {
            Purpose::Initial | Purpose::Retry => {}
            Purpose::Grant | Purpose::Delivery => {
                self.focus.ticket.withdraw();
                return Err(fail(UI_TICKET, Refusal::WrongPreview));
            }
        }
        let medium = commit.medium();
        let path = match medium {
            Medium::Codes => None,
            Medium::File => dialogs.save("entrega.slines"),
        };
        self.require_open()?;
        let output = output(medium, &path);
        let result = match self.ticket(&commit.preview_id)? {
            Pending::Initial { source, preview } => {
                let (mut ports, drafting) = self.issuing()?;
                app::initial::commit_initial(
                    &mut ports,
                    drafting,
                    *source,
                    preview,
                    output,
                    commit.confirm_all,
                )?
            }
            Pending::Retry { id, operation_id } => {
                let (mut store, adapters) = self.any_store()?;
                let mut ports = any_exchange(&mut store, adapters);
                app::retry::retry_export(&mut ports, &id, &operation_id, output)?
            }
            Pending::Grant { .. } | Pending::Delivery(_) => {
                return Err(fail(UI_TICKET, Refusal::WrongPreview));
            }
        };
        self.finish_export(result)
    }
    pub(super) fn decide(&mut self, decide: &Decide, dialogs: &dyn Dialogs) -> Result<(), Failure> {
        self.role(DesktopMode::Source)?;
        // Antes de preguntar dónde guardar: la vista debe valer y ser la de
        // una petición.
        if self.ticket_purpose(&decide.preview_id)? != Purpose::Grant {
            self.focus.ticket.withdraw();
            return Err(fail(UI_TICKET, Refusal::ReviewRequest));
        }
        let (decision, medium) = (decide.decision(), decide.medium());
        let approve = decision != Decision::Deny;
        // Solo una concesión que sale como archivo necesita una ruta.
        let path = if approve && medium == Medium::File {
            dialogs.save("ampliacion.slines")
        } else {
            None
        };
        self.require_open()?;
        let Pending::Grant { id, preview } = self.ticket(&decide.preview_id)? else {
            return Err(fail(UI_TICKET, Refusal::ReviewRequest));
        };
        let result = app::grant::decide_request(
            &mut self.source_exchange()?,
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
    /// Petición abierta por la fuente: enseña lo que quedaría a la vista.
    pub(super) fn review_request(&mut self, opened: RequestPreview) {
        let view = PreviewView::of_source(&opened.source, &opened.preview, Purpose::Grant);
        self.focus.current = Some(opened.receipt_id.clone());
        self.show_ticket(
            Pending::Grant {
                id: opened.receipt_id,
                preview: opened.preview,
            },
            view,
        );
    }
}
