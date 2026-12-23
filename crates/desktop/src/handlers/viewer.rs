//! Lector: aceptar entregas y ampliaciones, pedir más contexto y cotejar el
//! recibo con la fuente.
use super::super::{
    LOG_TARGET,
    action::DesktopMode,
    action::Medium,
    controller::{Controller, Dialogs},
    failure::{Failure, UI_TICKET, fail},
    session::Pending,
    view::{Notice, PreviewView, Refusal, Screen},
};
use super::output;
use sealedlines_app::{
    self as app, ExportResult,
    import::{DeliveryKind, IncomingDelivery},
};
use sealedlines_protocol::{Comparison, Error};

impl Controller {
    /// Entrega o ampliación abierta por el lector: enseña qué añadiría.
    pub(super) fn review_delivery(&mut self, delivery: IncomingDelivery) {
        let view =
            PreviewView::of_delivery(delivery.receipt_id.clone(), delivery.positions.clone());
        self.show_ticket(Pending::Delivery(delivery), view);
    }
    pub(super) fn accept_delivery(&mut self, preview_id: &str) -> Result<(), Failure> {
        self.role(DesktopMode::Viewer)?;
        let Pending::Delivery(delivery) = self.ticket(preview_id)? else {
            return Err(fail(UI_TICKET, Refusal::ReviewDelivery));
        };
        let accepted = app::import::accept_delivery(self.vault()?, &delivery)?;
        // Lo que se dice sale de lo que de verdad cambió: una entrega ya
        // incorporada, inicial o ampliación, no añade nada.
        self.display.notice = Some(match (delivery.kind, accepted.added.first()) {
            (_, None) => Notice::AlreadyVerified,
            (DeliveryKind::Initial, Some(_)) => Notice::DeliveryVerified,
            (DeliveryKind::Grant, Some(position)) => Notice::GrantVerified {
                position: *position,
            },
        });
        tracing::info!(
            target: LOG_TARGET,
            event_name = "delivery.accepted",
            kind = delivery.kind.operation().as_str(),
            result = accepted.result.token(),
            count = accepted.added.len(),
            "Entrega incorporada al expediente"
        );
        self.open_case(delivery.receipt_id)?;
        if let Screen::Case { case } = &mut self.display.screen {
            case.new_positions = accepted.added;
        }
        Ok(())
    }
    pub(super) fn request(
        &mut self,
        position: u16,
        medium: Medium,
        dialogs: &dyn Dialogs,
    ) -> Result<(), Failure> {
        self.role(DesktopMode::Viewer)?;
        let id = self.id()?;
        let path = match medium {
            Medium::Codes => None,
            Medium::File => dialogs.save("solicitud.slines"),
        };
        self.vault()?;
        let output = output(medium, &path);
        let result = app::request::make_request(&mut self.exchange()?, &id, position, output)?;
        // Guardado cancelado: no se ha creado ninguna petición.
        if result != ExportResult::Cancelled {
            tracing::info!(
                target: LOG_TARGET,
                event_name = "request.created",
                "Petición de ampliación creada"
            );
        }
        self.finish_export(result)
    }
    pub(super) fn compare(&mut self, id: &str) -> Result<(), Failure> {
        self.role(DesktopMode::Viewer)?;
        let case_id = self.id()?;
        let comparison = app::request::compare_receipt(self.vault()?, &case_id, id)?;
        self.open_case(case_id)?;
        if comparison == Comparison::Matched {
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
        self.role(DesktopMode::Viewer)?;
        let id = self.id()?;
        app::request::cancel_request(self.vault()?, &id, position)?;
        tracing::info!(
            target: LOG_TARGET,
            event_name = "request.cancelled",
            "Petición pendiente cancelada"
        );
        self.open_case(id)
    }
    pub(super) fn reactivate_request(&mut self, position: u16) -> Result<(), Failure> {
        self.role(DesktopMode::Viewer)?;
        let id = self.id()?;
        app::request::reactivate_request(self.vault()?, &id, position)?;
        tracing::info!(
            target: LOG_TARGET,
            event_name = "request.reactivated",
            "Petición cancelada reactivada"
        );
        self.open_case(id)
    }
}
