//! Lector: aceptar entregas y ampliaciones, pedir más contexto y cotejar el
//! recibo con la fuente.
use super::super::{
    LOG_TARGET,
    action::DesktopMode,
    controller::{Controller, Dialogs},
    failure::{Failure, UI_TICKET, fail},
    session::Pending,
    view::{Line, PreviewView, Screen},
};
use super::output;
use crate::{
    Error, ImportResult, Operation,
    app::{self, ExportResult, import::Incoming},
};

impl Controller {
    /// Archivo de intercambio abierto en modo lector: entrega o ampliación.
    pub(super) fn open_delivery(&mut self, incoming: Incoming) -> Result<(), Failure> {
        self.role(DesktopMode::Viewer)?;
        let delivery = app::import::open_delivery(self.vault()?, incoming)?;
        let view =
            PreviewView::of_delivery(delivery.receipt_id.clone(), delivery.positions.clone());
        self.show_ticket(Pending::Delivery(delivery), view);
        Ok(())
    }
    pub(in crate::desktop) fn accept_delivery(&mut self, preview_id: &str) -> Result<(), Failure> {
        self.role(DesktopMode::Viewer)?;
        let Pending::Delivery(delivery) = self.ticket(preview_id)? else {
            return Err(fail(UI_TICKET, "Revisa la entrega"));
        };
        let accepted = app::import::accept_delivery(self.vault()?, &delivery)?;
        let initial = delivery.initial;
        let applied = accepted.result == ImportResult::Applied;
        self.display.message = if initial {
            "La firma coincide con la clave incluida. Todavía no has cotejado el recibo con la fuente".into()
        } else if applied {
            format!(
                "El mensaje {:02} coincide con el recibo inicial",
                accepted.added.first().copied().unwrap_or_default()
            )
        } else {
            "Ya se había comprobado. No se ha modificado el expediente".into()
        };
        self.open_case(delivery.receipt_id)?;
        if let Screen::Case { case } = &mut self.display.screen {
            // En la entrega inicial todo lo visible es nuevo.
            let count = if initial {
                case.lines
                    .iter()
                    .filter(|l| matches!(l, Line::Revealed { .. }))
                    .count()
            } else {
                accepted.added.len()
            };
            let kind = if initial {
                Operation::Initial
            } else {
                Operation::Grant
            };
            tracing::info!(
                target: LOG_TARGET,
                event_name = "delivery.accepted",
                kind = kind.as_str(),
                result = if applied {
                    "applied"
                } else {
                    "already_applied"
                },
                count,
                "Entrega incorporada al expediente"
            );
            case.new_positions = accepted.added;
        }
        Ok(())
    }
    pub(in crate::desktop) fn request(
        &mut self,
        position: u16,
        codes: bool,
        dialogs: &dyn Dialogs,
    ) -> Result<(), Failure> {
        self.role(DesktopMode::Viewer)?;
        let id = self.id()?;
        let path = if codes {
            None
        } else {
            dialogs.save("solicitud.slines")
        };
        self.vault()?;
        let result =
            app::request::make_request(&mut self.exchange()?, &id, position, output(codes, &path))?;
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
    pub(in crate::desktop) fn compare(&mut self, id: &str) -> Result<(), Failure> {
        self.role(DesktopMode::Viewer)?;
        let case_id = self.id()?;
        let matched = app::request::compare_receipt(self.vault()?, &case_id, id)?;
        self.open_case(case_id)?;
        if matched {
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
    pub(in crate::desktop) fn cancel_request(&mut self, position: u16) -> Result<(), Failure> {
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
    pub(in crate::desktop) fn reactivate_request(&mut self, position: u16) -> Result<(), Failure> {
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
