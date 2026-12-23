//! Lector: aceptar entregas y ampliaciones, pedir más contexto y cotejar el
//! recibo con la fuente.
use super::super::{
    LOG_TARGET,
    action::DesktopMode,
    controller::{Controller, Dialogs},
    failure::{
        Failure, UI_EXCHANGE_KIND, UI_TICKET, bad_delivery, bad_positions, bad_reference, fail,
    },
    session::Pending,
    view::{Line, PreviewView, Screen},
};
use super::{KIND_GRANT, KIND_INITIAL, output};
use crate::{
    Document, ImportResult,
    app::{self, ExportResult},
    read_compact, read_document, verify_initial,
};
use serde_json::Value;

/// Contenido firmado de la entrega que viaja dentro de un sobre.
pub(super) fn delivery_payload(envelope: &Value) -> Result<Value, Failure> {
    let (_, payload) = read_compact(envelope["delivery"].as_str().ok_or_else(bad_delivery)?)?;
    Ok(read_document(Document::Delivery, &payload)?)
}
/// Posiciones que una ampliación añade. El esquema ya las acotó; lo que no
/// quepa queda como 0, que no es una posición.
fn granted_positions(payload: &Value) -> Result<Vec<u16>, Failure> {
    Ok(payload["slots"]
        .as_array()
        .ok_or_else(bad_positions)?
        .iter()
        .map(|slot| {
            slot.as_u64()
                .and_then(|slot| u16::try_from(slot).ok())
                .unwrap_or(0)
        })
        .collect())
}

impl Controller {
    /// Archivo de intercambio abierto en modo lector: entrega o ampliación.
    pub(super) fn open_delivery(
        &mut self,
        envelope: &Value,
        kind: &str,
        bytes: Vec<u8>,
    ) -> Result<(), Failure> {
        self.role(DesktopMode::Viewer)?;
        let (id, positions, initial) = if kind == KIND_INITIAL {
            let verified = verify_initial(&bytes)?;
            (verified.receipt_id().to_owned(), verified.positions(), true)
        } else if kind == KIND_GRANT {
            let (id, positions) = self.check_grant(envelope, &bytes)?;
            (id, positions, false)
        } else {
            return Err(fail(
                UI_EXCHANGE_KIND,
                "En este modo solo se abren entregas o ampliaciones",
            ));
        };
        let view = PreviewView::of_delivery(id.clone(), positions);
        self.show_ticket(Pending::Delivery { id, bytes, initial }, view);
        Ok(())
    }
    /// Comprueba una ampliación contra el expediente sin incorporarla.
    fn check_grant(
        &mut self,
        envelope: &Value,
        bytes: &[u8],
    ) -> Result<(String, Vec<u16>), Failure> {
        let payload = delivery_payload(envelope)?;
        let id = payload["receiptId"]
            .as_str()
            .ok_or_else(bad_reference)?
            .to_owned();
        let mut candidate = self.vault()?.load_viewer(&id)?;
        // Candidato desechable: mismas comprobaciones, sin
        // anunciar una incorporación que no se guarda.
        candidate.preview_delivery(bytes)?;
        let positions = granted_positions(&payload)?;
        Ok((id, positions))
    }
    pub(in crate::desktop) fn accept_delivery(&mut self, preview_id: &str) -> Result<(), Failure> {
        self.role(DesktopMode::Viewer)?;
        let Pending::Delivery { id, bytes, initial } = self.ticket(preview_id)? else {
            return Err(fail(UI_TICKET, "Revisa la entrega"));
        };
        let mut added = Vec::new();
        let mut applied = true;
        if initial {
            app::accept_initial(self.vault()?, &bytes)?;
            self.display.message = "La firma coincide con la clave incluida. Todavía no has cotejado el recibo con la fuente".into();
        } else if app::accept_grant(self.vault()?, &id, &bytes)? == ImportResult::Applied {
            let envelope = read_document(Document::Envelope, &bytes)?;
            added = granted_positions(&delivery_payload(&envelope)?)?;
            self.display.message =
                format!("El mensaje {:02} coincide con el recibo inicial", added[0]);
        } else {
            applied = false;
            self.display.message =
                "Ya se había comprobado. No se ha modificado el expediente".into();
        }
        self.open_case(id)?;
        if let Screen::Case { case } = &mut self.display.screen {
            // En la entrega inicial todo lo visible es nuevo.
            let count = if initial {
                case.lines
                    .iter()
                    .filter(|l| matches!(l, Line::Revealed { .. }))
                    .count()
            } else {
                added.len()
            };
            tracing::info!(
                target: LOG_TARGET,
                event_name = "delivery.accepted",
                kind = if initial { "initial" } else { "grant" },
                result = if applied {
                    "applied"
                } else {
                    "already_applied"
                },
                count,
                "Entrega incorporada al expediente"
            );
            case.new_positions = added;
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
        let result = app::make_request(self.vault()?, &id, position, output(codes, &path))?;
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
        let mut case = self.vault()?.load_viewer(&case_id)?;
        let result = case.compare_receipt(id);
        self.vault()?.save_viewer(&case)?;
        self.open_case(case_id)?;
        match result {
            Ok(()) => tracing::info!(
                target: LOG_TARGET,
                event_name = "receipt.compared",
                result = "matched",
                "El recibo coincide con el de la fuente"
            ),
            Err(_) => tracing::warn!(
                target: LOG_TARGET,
                event_name = "receipt.compared",
                result = "mismatch",
                "El recibo no coincide con el de la fuente"
            ),
        }
        Ok(result?)
    }
    pub(in crate::desktop) fn cancel_request(&mut self, position: u16) -> Result<(), Failure> {
        self.role(DesktopMode::Viewer)?;
        let id = self.id()?;
        let mut case = self.vault()?.load_viewer(&id)?;
        case.cancel_request(position)?;
        self.vault()?.save_viewer(&case)?;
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
        let mut case = self.vault()?.load_viewer(&id)?;
        case.reactivate_request(position)?;
        self.vault()?.save_viewer(&case)?;
        tracing::info!(
            target: LOG_TARGET,
            event_name = "request.reactivated",
            "Petición cancelada reactivada"
        );
        self.open_case(id)
    }
}
