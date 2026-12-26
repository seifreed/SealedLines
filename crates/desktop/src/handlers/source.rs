//! Fuente: vista previa de la entrega inicial, emisión, decisión sobre una
//! petición y nuevo destinatario para un tramo ya emitido.
use super::super::{
    LOG_TARGET,
    action::payload::{Commit, Decide},
    controller::Controller,
    failure::{Failure, UI_TICKET, fail},
    ids,
    question::Progress,
    session::Pending,
    session::any_exchange,
    view::{PreviewView, Purpose, Refusal},
};
use super::{Asked, Outgoing, Unanswered, destination_taken};
use sealedlines_app::policy::Validity;
use sealedlines_app::{self as app, OperationId, cases::AnyCase, grant::RequestPreview};
use sealedlines_protocol::{Decision, SourceCase, SourcePreview};

/// Lo que emite `commit`: una entrega inicial revisada o una salida ya
/// reservada que se exporta otra vez.
pub(crate) enum Emission {
    /// Entrega inicial revisada.
    Initial {
        /// El expediente que se crearía.
        source: Box<SourceCase>,
        /// Lo que quedaría a la vista.
        preview: SourcePreview,
    },
    /// Salida reservada que se repite.
    Retry {
        /// Recibo del expediente.
        id: String,
        /// Salida reservada.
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

impl Controller {
    pub(super) fn preview_initial(&mut self, label: String, slots: &[u16]) -> Result<(), Failure> {
        self.focus.ticket.withdraw();
        let draft = self.drafting.draft()?.to_vec();
        // El borrador llega tal cual lo dejó la persona, sin que la interfaz
        // lo valide: si la aplicación o el dominio lo rechazan, su motivo
        // dice qué revisar y el borrador sigue en pantalla.
        let (source, preview) =
            app::initial::preview_initial(&mut self.source_exchange()?, draft, label, slots)?;
        let view = PreviewView::of_source(ids::ticket_id(), &source, &preview, Purpose::Initial);
        self.show_ticket(
            Pending::Initial {
                source: Box::new(source),
                preview,
            },
            view,
        );
        Ok(())
    }
    /// Emite lo que enseñaba la vista que cita `commit`, tras preguntar
    /// dónde guardarlo si sale como archivo.
    pub(super) fn commit(&mut self, commit: &Commit) -> Result<Progress, Failure> {
        let reviewed = self.reviewed_emission(commit);
        let outgoing = self.or_leave_review(reviewed)?;
        self.ask_where(commit.medium(), commit.file.as_ref(), outgoing)
    }
    /// Lo que se va a emitir, comprobado antes de preguntar dónde guardar:
    /// la vista debe valer, ser de las que se emiten y no llevar nada que ya
    /// se sepa que se rechazará. Una que no pasa queda gastada.
    fn reviewed_emission(&mut self, commit: &Commit) -> Result<Outgoing, Failure> {
        let (pending, validity) = self.ticket_before_asking(&commit.preview_id)?;
        let emission = Emission::of(pending)?;
        self.check_emission(&emission, commit.confirm_all)?;
        Ok(Outgoing::Emission {
            emission,
            validity,
            confirm_all: commit.confirm_all,
        })
    }
    /// Lo que ya se sabe que impediría emitir. Una salida reservada ya se
    /// comprobó al enseñar su vista.
    fn check_emission(&mut self, emission: &Emission, confirm_all: bool) -> Result<(), Failure> {
        if let Emission::Initial { source, preview } = emission {
            let ports = self.source_exchange()?;
            app::initial::check_initial(&*ports.store, source, preview, confirm_all)?;
        }
        Ok(())
    }
    /// Emite por el destino que resultó de preguntar. Sin destino no se
    /// emite nada: la vista ya está gastada y se vuelve al borrador o al
    /// expediente, que siguen como estaban, con el aviso o el motivo.
    pub(super) fn emit(
        &mut self,
        emission: Emission,
        validity: Validity,
        confirm_all: bool,
        asked: Asked,
    ) -> Result<(), Failure> {
        let destination = match asked {
            Asked::To(destination) => destination,
            Asked::Not(Unanswered::Cancelled) => {
                return self.cancel_export();
            }
            Asked::Not(Unanswered::Taken) => return Err(destination_taken()),
        };
        self.in_time(validity)?;
        let output = destination.output();
        let (result, case): (_, AnyCase) = match emission {
            Emission::Initial { source, preview } => {
                let (mut ports, drafting) = self.issuing()?;
                let committed = app::initial::commit_initial(
                    &mut ports,
                    drafting,
                    *source,
                    preview,
                    output,
                    confirm_all,
                )?;
                (committed.result, committed.case.into())
            }
            Emission::Retry { id, operation_id } => {
                let (mut store, adapters) = self.any_store()?;
                let mut ports = any_exchange(&mut store, adapters);
                let retried = app::retry::retry_export(&mut ports, &id, &operation_id, output)?;
                (retried.result, retried.case)
            }
        };
        self.finish_export(result, case)
    }
    /// Aplica la decisión de la fuente sobre la petición que enseñaba la
    /// vista que cita `decide`. Solo una concesión tiene salida, y solo
    /// entonces se pregunta dónde guardarla.
    pub(super) fn decide(&mut self, decide: &Decide) -> Result<Progress, Failure> {
        let reviewed = self.reviewed_decision(decide);
        match self.or_leave_review(reviewed)? {
            Some(outgoing) => self.ask_where(decide.medium(), decide.file.as_ref(), outgoing),
            None => Ok(Progress::Done),
        }
    }
    /// La concesión que queda por sacar, comprobada antes de preguntar dónde
    /// guardar: la vista debe valer, ser la de una petición y no faltarle
    /// ninguna confirmación. Una negativa se aplica aquí y no deja nada por
    /// sacar.
    fn reviewed_decision(&mut self, decide: &Decide) -> Result<Option<Outgoing>, Failure> {
        let (pending, validity) = self.ticket_before_asking(&decide.preview_id)?;
        let Pending::Grant { id, preview } = pending else {
            return Err(fail(UI_TICKET, Refusal::ReviewRequest));
        };
        let decision = decide.decision();
        app::grant::check_decision(&preview, decision)?;
        match decision {
            Decision::Deny => {
                self.in_time(validity)?;
                let denied = app::grant::deny_request(&mut self.source_exchange()?, &id, preview)?;
                decided(decision);
                self.finish_export(denied.result, denied.case)?;
                Ok(None)
            }
            Decision::Approve { confirm_all } => Ok(Some(Outgoing::Grant {
                id,
                preview,
                validity,
                confirm_all,
            })),
        }
    }
    /// Concede la petición por el destino que resultó de preguntar.
    pub(super) fn grant(
        &mut self,
        id: String,
        preview: SourcePreview,
        validity: Validity,
        confirm_all: bool,
        asked: Asked,
    ) -> Result<(), Failure> {
        let destination = match asked {
            Asked::To(destination) => destination,
            Asked::Not(why) => {
                return self.still_undecided(why, Pending::Grant { id, preview }, validity);
            }
        };
        self.in_time(validity)?;
        let ports = &mut self.source_exchange()?;
        let granted =
            app::grant::grant_request(ports, &id, preview, confirm_all, destination.output())?;
        decided(Decision::Approve { confirm_all });
        self.finish_export(granted.result, granted.case)
    }
    /// La concesión no llegó a tener destino: no se ha decidido nada. La
    /// petición revisada no está guardada en ningún sitio (solo en el
    /// archivo o en los códigos que la persona ya leyó), así que no se
    /// vuelve al expediente: la misma vista sigue en pantalla, a la espera
    /// de la decisión, y se dice por qué no salió.
    fn still_undecided(
        &mut self,
        why: Unanswered,
        pending: Pending,
        validity: Validity,
    ) -> Result<(), Failure> {
        self.keep_reviewing(pending, validity);
        match why {
            Unanswered::Taken => Err(destination_taken()),
            Unanswered::Cancelled => {
                self.export_cancelled();
                Ok(())
            }
        }
    }
    /// Petición abierta por la fuente: enseña lo que quedaría a la vista.
    pub(super) fn review_request(&mut self, opened: RequestPreview) {
        let view = PreviewView::of_source(
            ids::ticket_id(),
            &opened.source,
            &opened.preview,
            Purpose::Grant,
        );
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

/// Constancia de la decisión de la fuente sobre una petición.
fn decided(decision: Decision) {
    tracing::info!(
        target: LOG_TARGET,
        event_name = "consent.decided",
        approve = decision != Decision::Deny,
        "Decisión de la fuente sobre la petición registrada"
    );
}
