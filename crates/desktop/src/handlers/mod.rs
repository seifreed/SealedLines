//! Un método del controlador por acción, repartidos por área. Aquí queda lo
//! que comparten los dos modos: abrir un archivo de intercambio y cerrar una
//! exportación.
pub(super) mod codes;
mod demo;
mod duress;
mod import;
mod source;
mod vault;
mod viewer;

use super::{
    LOG_TARGET,
    action::DesktopMode,
    controller::{Controller, Dialogs, FileKind},
    failure::Failure,
    routing::{ExchangeAction, Medium},
};
use sealedlines_app::{self as app, ExportResult, Output};
use std::path::PathBuf;

/// Medio de una salida: códigos en pantalla o la ruta elegida en el diálogo.
/// Como archivo y sin ruta, la persona canceló.
fn output(medium: Medium, path: &Option<PathBuf>) -> Option<Output<'_>> {
    match medium {
        Medium::Codes => Some(Output::Codes),
        Medium::File => path.as_deref().map(Output::File),
    }
}
/// Solo una palabra fija por variante: llevan identificadores dentro.
fn log_export(result: &ExportResult) {
    match result {
        ExportResult::Cancelled => tracing::info!(
            target: LOG_TARGET,
            event_name = "delivery.export_result",
            result = "cancelled",
            "Exportación cancelada; no se ha creado un archivo"
        ),
        ExportResult::Denied => tracing::info!(
            target: LOG_TARGET,
            event_name = "delivery.export_result",
            result = "denied",
            "Petición denegada; no se ha creado respuesta"
        ),
        ExportResult::Written { .. } => tracing::info!(
            target: LOG_TARGET,
            event_name = "delivery.export_result",
            result = "written",
            "Archivo de intercambio creado"
        ),
        ExportResult::Pending { .. } => tracing::warn!(
            target: LOG_TARGET,
            event_name = "delivery.export_result",
            result = "pending",
            "Exportación sin confirmar; puede repetirse desde las salidas"
        ),
        ExportResult::Reserved { .. } => tracing::info!(
            target: LOG_TARGET,
            event_name = "delivery.export_result",
            result = "reserved",
            "Salida reservada sin archivo para mostrarla como códigos"
        ),
    }
}

impl Controller {
    pub(super) fn handle_exchange(
        &mut self,
        action: ExchangeAction,
        dialogs: &dyn Dialogs,
    ) -> Result<(), Failure> {
        match action {
            ExchangeAction::PreviewInitial { label, slots } => self.preview_initial(label, &slots),
            ExchangeAction::Commit {
                preview_id,
                confirm_all,
                medium,
            } => self.commit(&preview_id, confirm_all, medium, dialogs),
            ExchangeAction::Decide {
                preview_id,
                decision,
                medium,
            } => self.decide(&preview_id, decision, medium, dialogs),
            ExchangeAction::Choose => self.choose_exchange(dialogs),
            ExchangeAction::AcceptDelivery { preview_id } => self.accept_delivery(&preview_id),
            ExchangeAction::Request { position, medium } => self.request(position, medium, dialogs),
            ExchangeAction::Compare { id } => self.compare(&id),
            ExchangeAction::CancelRequest { position } => self.cancel_request(position),
            ExchangeAction::ReactivateRequest { position } => self.reactivate_request(position),
        }
    }
    /// Cierra una exportación: anota su resultado y enseña lo que toca.
    fn finish_export(&mut self, result: ExportResult) -> Result<(), Failure> {
        log_export(&result);
        match result {
            ExportResult::Cancelled => {
                self.display.message = "Cancelado. No se ha creado un archivo".into();
                self.focus.ticket = None;
                self.list(0)?;
            }
            ExportResult::Denied => {
                self.display.message =
                    "Petición denegada solo en este dispositivo. No se ha creado respuesta".into();
                self.open_case(self.id()?)?;
            }
            ExportResult::Written { receipt_id, .. } => {
                self.display.message =
                    "Archivo creado. Envíalo por un canal privado. Esto no confirma su recepción"
                        .into();
                self.drafting.draft = None;
                self.open_case(receipt_id)?;
            }
            ExportResult::Pending { receipt_id, .. } => {
                self.display.message = "El archivo podría haberse guardado. Puedes repetir la exportación desde las salidas".into();
                self.drafting.draft = None;
                self.open_case(receipt_id)?;
            }
            ExportResult::Reserved {
                receipt_id,
                operation_id,
            } => {
                self.drafting.draft = None;
                // Si algo impide dibujarla, la salida sigue en el expediente.
                self.open_case(receipt_id.clone())?;
                self.show_codes(receipt_id, &operation_id)?;
            }
        }
        Ok(())
    }
    /// Exige el almacén abierto y que el expediente abierto del lector admita
    /// intercambios: la misma regla que proyecta `can_exchange`.
    pub(super) fn require_exchange(&mut self) -> Result<(), Failure> {
        let viewer = self.session.mode == Some(DesktopMode::Viewer);
        let current = self.focus.current.clone();
        let vault = self.vault()?;
        if let Some(id) = current.filter(|_| viewer) {
            app::cases::check_exchange(vault, &id)?;
        }
        Ok(())
    }
    fn choose_exchange(&mut self, dialogs: &dyn Dialogs) -> Result<(), Failure> {
        self.require_exchange()?;
        let path = dialogs.open(FileKind::Exchange);
        self.vault()?;
        if path.is_none() {
            tracing::debug!(
                target: LOG_TARGET,
                event_name = "exchange.dialog_cancelled",
                mode = self.session.mode_token(),
                "Selección de archivo de intercambio cancelada"
            );
        }
        if let Some(path) = path {
            let bytes = app::import::read_exchange(&*self.adapters.files, &path)?;
            self.open_exchange(bytes)?;
        }
        Ok(())
    }
    /// Bytes de un archivo de intercambio, vengan del diálogo o de la cámara:
    /// las mismas comprobaciones y la misma vista de decisión.
    pub(super) fn open_exchange(&mut self, bytes: Vec<u8>) -> Result<(), Failure> {
        let incoming = app::import::classify(bytes)?;
        let kind = incoming.kind().as_str();
        // Quien llega aquí tiene el almacén abierto y, por tanto, un modo.
        let mode = self.session.mode.unwrap_or(DesktopMode::Viewer);
        let source = mode == DesktopMode::Source;
        let size = incoming.size();
        if !incoming.belongs_to(mode.core()) {
            tracing::warn!(
                target: LOG_TARGET,
                event_name = "exchange.kind_rejected",
                mode = self.session.mode_token(),
                kind,
                bytes = size,
                "El tipo de archivo no corresponde a este modo"
            );
        }
        if source {
            self.open_request(&incoming)?;
        } else {
            self.open_delivery(incoming)?;
        }
        // Solo tras superar el modo y las comprobaciones: el archivo
        // queda a la espera de la decisión, sin aceptar todavía.
        tracing::info!(
            target: LOG_TARGET,
            event_name = "exchange.opened",
            mode = self.session.mode_token(),
            kind,
            bytes = size,
            "Archivo de intercambio comprobado; pendiente de decisión"
        );
        Ok(())
    }
}
