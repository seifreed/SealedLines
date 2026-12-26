//! Lector: aceptar entregas y ampliaciones, pedir más contexto y cotejar el
//! recibo con la fuente.
use super::super::{
    LOG_TARGET,
    action::{Medium, payload::Request},
    controller::Controller,
    failure::{Failure, UI_TICKET, fail},
    ids,
    question::Progress,
    session::Pending,
    view::{Notice, PreviewView, Refusal, Screen},
};
use super::{Asked, Outgoing, Unanswered, destination_taken};
use sealedlines_app::{
    self as app,
    import::{DeliveryKind, IncomingDelivery},
};
use sealedlines_protocol::{Comparison, Error};

impl Controller {
    /// Entrega o ampliación abierta por el lector: enseña qué añadiría.
    pub(super) fn review_delivery(&mut self, delivery: IncomingDelivery) {
        let view = PreviewView::of_delivery(
            ids::ticket_id(),
            delivery.receipt_id().to_owned(),
            delivery.positions().to_vec(),
        );
        self.show_ticket(Pending::Delivery(delivery), view);
    }
    pub(super) fn accept_delivery(&mut self, preview_id: &str) -> Result<(), Failure> {
        let outcome = self.accept_reviewed(preview_id);
        self.or_leave_review(outcome)
    }
    /// Incorpora la entrega que enseñaba la vista `preview_id`.
    fn accept_reviewed(&mut self, preview_id: &str) -> Result<(), Failure> {
        let Pending::Delivery(delivery) = self.ticket(preview_id)? else {
            return Err(fail(UI_TICKET, Refusal::ReviewDelivery));
        };
        let accepted = app::import::accept_delivery(self.viewer()?, &delivery)?;
        // Lo que se dice sale de lo que de verdad cambió: una entrega ya
        // incorporada, inicial o ampliación, no añade nada.
        self.display.notice = Some(match (delivery.kind(), accepted.added.first()) {
            (_, None) => Notice::AlreadyVerified,
            (DeliveryKind::Initial, Some(_)) => Notice::DeliveryVerified,
            (DeliveryKind::Grant, Some(position)) => Notice::GrantVerified {
                position: *position,
            },
        });
        tracing::info!(
            target: LOG_TARGET,
            event_name = "delivery.accepted",
            kind = delivery.kind().operation().as_str(),
            result = accepted.result.token(),
            count = accepted.added.len(),
            "Entrega incorporada al expediente"
        );
        self.show_case(accepted.case)?;
        if let Screen::Case { case } = &mut self.display.screen {
            case.new_positions = accepted.added;
        }
        Ok(())
    }
    /// Pide una posición privada del expediente abierto, tras preguntar
    /// dónde guardar la petición si sale como archivo.
    pub(super) fn request(&mut self, request: &Request) -> Result<Progress, Failure> {
        let (id, position) = (self.id()?, request.position);
        // Antes de preguntar dónde guardar: la petición debe ser de las que
        // el expediente acepta ahora, la misma regla que proyecta
        // `requestable`. Como códigos no se pregunta nada: la petición se
        // crea en esta misma acción, que aplica esa regla al crearla, y el
        // expediente no se restaura dos veces para decir lo mismo.
        if request.medium() == Medium::File {
            app::request::check_request(self.viewer()?, &id, position)?;
        }
        let outgoing = Outgoing::Request { id, position };
        self.ask_where(request.medium(), request.file.as_ref(), outgoing)
    }
    /// Crea la petición y la saca por el destino que resultó de preguntar.
    /// Sin destino nada se ha pedido: el expediente sigue en pantalla.
    pub(super) fn ask_source(
        &mut self,
        id: &str,
        position: u16,
        asked: Asked,
    ) -> Result<(), Failure> {
        let destination = match asked {
            Asked::To(destination) => destination,
            Asked::Not(Unanswered::Cancelled) => {
                return self.cancel_export();
            }
            Asked::Not(Unanswered::Taken) => return Err(destination_taken()),
        };
        // La petición creada la anuncia el dominio, que es quien la crea.
        let made = app::request::make_request(
            &mut self.viewer_exchange()?,
            id,
            position,
            destination.output(),
        )?;
        self.finish_export(made.result, made.case)
    }
    pub(super) fn compare(&mut self, id: &str) -> Result<(), Failure> {
        let case_id = self.id()?;
        let compared = app::request::compare_receipt(self.viewer()?, &case_id, id)?;
        self.show_case(compared.case)?;
        if compared.result == Comparison::Matched {
            tracing::info!(
                target: LOG_TARGET,
                event_name = "receipt.compared",
                result = "matched",
                "El recibo coincide con el de la fuente"
            );
            Ok(())
        } else {
            tracing::warn!(
                target: LOG_TARGET,
                event_name = "receipt.compared",
                result = "mismatch",
                "El recibo no coincide con el de la fuente"
            );
            Err(Error::CompareMismatch.into())
        }
    }
    pub(super) fn cancel_request(&mut self, position: u16) -> Result<(), Failure> {
        let id = self.id()?;
        let case = app::request::cancel_request(self.viewer()?, &id, position)?;
        tracing::info!(
            target: LOG_TARGET,
            event_name = "request.cancelled",
            "Petición pendiente cancelada"
        );
        self.show_case(case)
    }
    pub(super) fn reactivate_request(&mut self, position: u16) -> Result<(), Failure> {
        let id = self.id()?;
        let case = app::request::reactivate_request(self.viewer()?, &id, position)?;
        tracing::info!(
            target: LOG_TARGET,
            event_name = "request.reactivated",
            "Petición cancelada reactivada"
        );
        self.show_case(case)
    }
}
