//! Un método del controlador por acción, repartidos por área. Aquí queda lo
//! que comparten los dos modos: abrir un archivo de intercambio, cerrar una
//! exportación y repetir una salida reservada.
pub(super) mod codes;
pub(super) mod demo;
mod duress;
mod import;
mod source;
mod vault;
mod viewer;

use super::{
    LOG_TARGET,
    action::DesktopMode,
    controller::{Controller, Dialogs},
    failure::{Failure, UI_DOCUMENT, bad_format, fail},
    session::Pending,
    view::{Line, PreviewView, reveal},
};
use crate::{
    Document,
    app::{self, ExportResult, Output},
    read_document,
    store::vault::Mode,
};
use serde_json::Value;
use std::path::PathBuf;

const KIND_REQUEST: &str = "request";
const KIND_INITIAL: &str = "initial";
const KIND_GRANT: &str = "grant";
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
/// El tipo de un sobre viene del archivo: solo se usa como palabra fija.
fn known_kind(kind: Option<&str>) -> Option<&'static str> {
    match kind {
        Some("request") => Some(KIND_REQUEST),
        Some("initial") => Some(KIND_INITIAL),
        Some("grant") => Some(KIND_GRANT),
        _ => None,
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
    pub(super) fn choose_exchange(&mut self, dialogs: &dyn Dialogs) -> Result<(), Failure> {
        self.vault()?;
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
            let bytes = app::read_exchange(&path)?;
            self.open_exchange(bytes)?;
        }
        Ok(())
    }
    /// Bytes de un archivo de intercambio, vengan del diálogo o de la cámara:
    /// las mismas comprobaciones y la misma vista de decisión.
    fn open_exchange(&mut self, bytes: Vec<u8>) -> Result<(), Failure> {
        let envelope = read_document(Document::Envelope, &bytes)?;
        let kind = envelope["kind"].as_str().ok_or_else(bad_format)?;
        let kind = known_kind(Some(kind)).unwrap_or(KIND_OTHER);
        let source = self.session.mode == Some(DesktopMode::Source);
        let size = bytes.len();
        if source != (kind == KIND_REQUEST) || kind == KIND_OTHER {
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
            self.open_request(&envelope, kind, &bytes)?;
        } else {
            self.open_delivery(&envelope, kind, bytes)?;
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
        let bytes = self.vault()?.outbox(&id, &operation)?;
        // La salida la reservó este almacén: si no supera sus propias
        // comprobaciones es un fallo de integridad, anotado una vez.
        let mode = self.vault()?.mode();
        let envelope = read_document(Document::Envelope, &bytes)
            .map_err(|e| app::outbox_mismatch(mode, "document", e))?;
        let (positions, lines) = if envelope["kind"] == KIND_REQUEST {
            let slot = envelope["slot"]
                .as_u64()
                .and_then(|slot| u16::try_from(slot).ok())
                .ok_or_else(|| {
                    app::outbox_mismatch(mode, "slot", crate::Error::Format);
                    fail(UI_DOCUMENT, "Posición inválida")
                })?;
            (vec![slot], Vec::new())
        } else {
            self.reserved_delivery(&id, &envelope, mode)?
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
    /// Posiciones y líneas de una entrega reservada, comprobada otra vez con
    /// la clave del propio expediente.
    fn reserved_delivery(
        &mut self,
        id: &str,
        envelope: &Value,
        mode: Mode,
    ) -> Result<(Vec<u16>, Vec<Line>), Failure> {
        let source = self.vault()?.load_source(id)?;
        let key = read_document(Document::Envelope, &source.retry_export(None)?)?["key"].take();
        // La salida la guardó este almacén: su rechazo no es un aviso.
        let verified = crate::viewer::verify(envelope, &key, crate::viewer::Origin::Stored)
            .map_err(|e| app::outbox_mismatch(mode, "verify", e))?;
        let positions = verified.positions();
        let lines = reveal(source.private_lines(), |position| {
            positions.contains(&position)
        });
        Ok((positions, lines))
    }
}
