//! Un método del controlador por acción, repartidos por área. Aquí queda lo
//! que comparten los dos modos: abrir un archivo de intercambio, cerrar una
//! exportación y repetir una salida reservada.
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
    controller::{Controller, Dialogs},
    failure::Failure,
    session::Pending,
    view::{PreviewView, reveal},
};
use sealedlines_app::{self as app, ExportResult, Mode, Output, retry::RetryPreview};
use sealedlines_protocol::Operation;
use std::path::PathBuf;

/// Palabra del registro para un sobre de un tipo que este lector no conoce.
const KIND_OTHER: &str = "other";

/// Medio de una salida: códigos en pantalla o la ruta elegida en el diálogo.
/// Sin códigos y sin ruta, la persona canceló.
fn output(codes: bool, path: &Option<PathBuf>) -> Option<Output<'_>> {
    if codes {
        Some(Output::Codes)
    } else {
        path.as_deref().map(Output::File)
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
        if let Some(id) = current.filter(|_| viewer)
            && !vault.load_viewer(&id)?.can_exchange()
        {
            return Err(sealedlines_protocol::Error::CompareMismatch.into());
        }
        Ok(())
    }
    pub(super) fn choose_exchange(&mut self, dialogs: &dyn Dialogs) -> Result<(), Failure> {
        self.require_exchange()?;
        let path = dialogs.open(false);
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
    fn open_exchange(&mut self, bytes: Vec<u8>) -> Result<(), Failure> {
        let incoming = app::import::classify(bytes)?;
        let kind = incoming.kind().map_or(KIND_OTHER, Operation::as_str);
        let source = self.session.mode == Some(DesktopMode::Source);
        let size = incoming.size();
        let mode = if source { Mode::Source } else { Mode::Viewer };
        if !incoming.belongs_to(mode) {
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
    /// Vuelve a enseñar una salida reservada antes de exportarla otra vez.
    pub(super) fn retry(&mut self, operation: String) -> Result<(), Failure> {
        let id = self.id()?;
        let (positions, lines) = match app::retry::preview_retry(self.vault()?, &id, &operation)? {
            RetryPreview::Request { position } => (vec![position], Vec::new()),
            RetryPreview::Delivery { lines, positions } => {
                let lines = reveal(&lines, |position| positions.contains(&position));
                (positions, lines)
            }
        };
        self.show_ticket(
            Pending::Retry {
                id: id.clone(),
                operation,
            },
            PreviewView::of_retry(id, positions, lines),
        );
        Ok(())
    }
}
