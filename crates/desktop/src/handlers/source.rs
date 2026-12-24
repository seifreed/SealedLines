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
use sealedlines_app::{self as app, ExportResult, OperationId, grant::RequestPreview};
use sealedlines_protocol::{Decision, SourceCase, SourcePreview};

/// Lo que emite `commit`: una entrega inicial revisada o una salida ya
/// reservada que se exporta otra vez.
enum Emission {
    Initial {
        source: Box<SourceCase>,
        preview: SourcePreview,
    },
    Retry {
        id: String,
        operation_id: OperationId,
    },
}
impl Emission {
    /// Lo pendiente de una vista, si es de las que se emiten. La de una
    /// petición o la de una entrega recibida se deciden con otra acción.
    fn of(pending: Pending) -> Result<Self, Failure> {
        match pending {
            Pending::Initial { source, preview } => Ok(Self::Initial { source, preview }),
            Pending::Retry { id, operation_id } => Ok(Self::Retry { id, operation_id }),
            Pending::Grant { .. } | Pending::Delivery(_) => {
                Err(fail(UI_TICKET, Refusal::WrongPreview))
            }
        }
    }
}

impl Emission {
    /// Lo que ya se sabe que impediría emitir, antes de preguntar dónde
    /// guardar. Una salida reservada ya se comprobó al enseñar su vista.
    fn check(&self, controller: &mut Controller, confirm_all: bool) -> Result<(), Failure> {
        if let Self::Initial { source, preview } = self {
            let ports = controller.source_exchange()?;
            app::initial::check_initial(&*ports.store, source, preview, confirm_all)?;
        }
        Ok(())
    }
}

impl Controller {
    pub(super) fn preview_initial(&mut self, label: String, slots: &[u16]) -> Result<(), Failure> {
        self.role(DesktopMode::Source)?;
        self.focus.ticket.withdraw();
        let draft = self.drafting.draft()?.to_vec();
        // El borrador llega tal cual lo dejó la persona, sin que la interfaz
        // lo valide: si la aplicación o el dominio lo rechazan, su motivo
        // dice qué revisar y el borrador sigue en pantalla.
        let (source, preview) =
            app::initial::preview_initial(&mut self.source_exchange()?, draft, label, slots)?;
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
        let outcome = self.emit_reviewed(commit, dialogs);
        self.or_leave_review(outcome)
    }
    /// Emite lo que enseñaba la vista que cita `commit`.
    fn emit_reviewed(&mut self, commit: &Commit, dialogs: &dyn Dialogs) -> Result<(), Failure> {
        self.require_open()?;
        // Antes de preguntar dónde guardar: la vista debe valer, ser de las
        // que se emiten y no llevar nada que ya se sepa que se rechazará.
        // Una que no pasa queda gastada.
        let (pending, validity) = self.ticket_before_asking(&commit.preview_id)?;
        let emission = Emission::of(pending)?;
        emission.check(self, commit.confirm_all)?;
        let medium = commit.medium();
        let path = match medium {
            Medium::Codes => None,
            Medium::File => dialogs.save("entrega.slines"),
        };
        self.require_open()?;
        self.in_time(validity)?;
        let output = output(medium, &path);
        let result = match emission {
            Emission::Initial { source, preview } => {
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
            Emission::Retry { id, operation_id } => {
                let (mut store, adapters) = self.any_store()?;
                let mut ports = any_exchange(&mut store, adapters);
                app::retry::retry_export(&mut ports, &id, &operation_id, output)?
            }
        };
        self.finish_export(result)
    }
    pub(super) fn decide(&mut self, decide: &Decide, dialogs: &dyn Dialogs) -> Result<(), Failure> {
        let outcome = self.decide_reviewed(decide, dialogs);
        self.or_leave_review(outcome)
    }
    /// Aplica la decisión de la fuente sobre la petición que enseñaba la
    /// vista que cita `decide`.
    fn decide_reviewed(&mut self, decide: &Decide, dialogs: &dyn Dialogs) -> Result<(), Failure> {
        self.role(DesktopMode::Source)?;
        // Antes de preguntar dónde guardar: la vista debe valer, ser la de
        // una petición y no faltarle ninguna confirmación.
        let (pending, validity) = self.ticket_before_asking(&decide.preview_id)?;
        let Pending::Grant { id, preview } = pending else {
            return Err(fail(UI_TICKET, Refusal::ReviewRequest));
        };
        let (decision, medium) = (decide.decision(), decide.medium());
        app::grant::check_decision(&preview, decision)?;
        let approve = decision != Decision::Deny;
        // Solo una concesión que sale como archivo necesita una ruta.
        let path = if approve && medium == Medium::File {
            dialogs.save("ampliacion.slines")
        } else {
            None
        };
        self.require_open()?;
        self.in_time(validity)?;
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
