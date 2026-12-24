//! Fuente: vista previa de la entrega inicial, emisión, decisión sobre una
//! petición y nuevo destinatario para un tramo ya emitido.
use super::super::{
    LOG_TARGET,
    action::{
        DesktopMode,
        payload::{Commit, Decide},
    },
    controller::{Controller, Dialogs},
    failure::{Failure, UI_TICKET, fail},
    session::Pending,
    session::any_exchange,
    view::{PreviewView, Purpose, Refusal},
};
use super::{Asked, destination_taken};
use sealedlines_app::policy::Validity;
use sealedlines_app::{self as app, ExportResult, OperationId, grant::RequestPreview};
use sealedlines_protocol::{Decision, SourceCase, SourcePreview};

/// Nombre que se propone para el archivo de una ampliación.
const GRANT_FILE: &str = "ampliacion.slines";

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
        let destination = match self.ask_where(commit.medium(), "entrega.slines", dialogs)? {
            Asked::To(destination) => destination,
            Asked::Cancelled => return self.finish_export(ExportResult::Cancelled),
            // La vista ya está gastada: se vuelve al borrador o al
            // expediente, que siguen como estaban, con el motivo.
            Asked::Taken => return Err(destination_taken()),
        };
        self.in_time(validity)?;
        let output = Some(destination.output());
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
        let decision = decide.decision();
        app::grant::check_decision(&preview, decision)?;
        let result = match decision {
            Decision::Deny => {
                self.in_time(validity)?;
                app::grant::deny_request(&mut self.source_exchange()?, &id, preview)?
            }
            // Solo una concesión tiene salida, y solo entonces se pregunta.
            Decision::Approve { confirm_all } => {
                let destination = match self.ask_where(decide.medium(), GRANT_FILE, dialogs)? {
                    Asked::To(destination) => destination,
                    undecided @ (Asked::Cancelled | Asked::Taken) => {
                        return self.still_undecided(
                            &undecided,
                            Pending::Grant { id, preview },
                            validity,
                        );
                    }
                };
                self.in_time(validity)?;
                let ports = &mut self.source_exchange()?;
                app::grant::grant_request(ports, &id, preview, confirm_all, destination.output())?
            }
        };
        tracing::info!(
            target: LOG_TARGET,
            event_name = "consent.decided",
            approve = decision != Decision::Deny,
            "Decisión de la fuente sobre la petición registrada"
        );
        self.finish_export(result)
    }
    /// La concesión no llegó a tener destino: no se ha decidido nada. La
    /// petición revisada no está guardada en ningún sitio (solo en el
    /// archivo o en los códigos que la persona ya leyó), así que no se
    /// vuelve al expediente: la misma vista sigue en pantalla, a la espera
    /// de la decisión, y se dice por qué no salió.
    fn still_undecided(
        &mut self,
        asked: &Asked,
        pending: Pending,
        validity: Validity,
    ) -> Result<(), Failure> {
        self.keep_reviewing(pending, validity);
        match asked {
            Asked::Taken => Err(destination_taken()),
            Asked::Cancelled | Asked::To(_) => {
                self.export_cancelled();
                Ok(())
            }
        }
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
