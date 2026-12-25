//! Códigos para la cámara del otro equipo: mostrar una salida reservada y
//! leer un envío con el lector.
use super::super::{
    LOG_TARGET,
    action::{Action, payload::ScanFrame},
    controller::{Controller, Reader},
    failure::{Failure, UI_STATE, fail},
    session::locked,
    view::{CodeMatrix, Notice, Refusal, Screen},
};
use sealedlines_app::{
    self as app, OperationId,
    codes::{Reading, Scan},
};
use sealedlines_protocol::codes::{self, CodeError};

/// Luminancia de una imagen, acotada antes de decodificar el base64.
fn decode_luma(luma: &str) -> Result<Vec<u8>, CodeError> {
    use base64::{Engine, prelude::BASE64_STANDARD};
    // Cuatro caracteres de base64 por cada tres bytes.
    if luma.len() > codes::MAX_PIXELS.div_ceil(3) * 4 {
        return Err(CodeError::Image);
    }
    BASE64_STANDARD.decode(luma).map_err(|_| CodeError::Image)
}

/// Pantalla del lector recién abierto, sin ninguna trama.
const EMPTY_SCAN: Screen = Screen::Scan {
    received: 0,
    total: 0,
};

impl Controller {
    /// Cualquier acción que no sea del lector lo cierra: no sobrevive a un
    /// cambio de pantalla. Cerrarlo no lee nada ni puede fallar: bloquear,
    /// volver al inicio o borrar no esperan a que el almacén responda.
    pub(crate) fn close_reader_before(&mut self, action: &Action) {
        if !action.is_polling() && !matches!(action, Action::ScanCancel {} | Action::ScanStart {}) {
            self.leave_scan();
        }
    }
    /// Muestra como códigos los bytes exactos de una salida ya reservada.
    pub(super) fn show_codes(
        &mut self,
        id: String,
        operation_id: &OperationId,
    ) -> Result<(), Failure> {
        // Se llega aquí desde una exportación y desde la respuesta a un
        // diálogo: obtener el almacén vuelve a mirar la sesión.
        self.require_open()?;
        let vault = self.session.vault.as_ref().ok_or_else(locked)?;
        let reserved =
            app::retry::reserved_codes(vault.index(), &*self.adapters.codes, &id, operation_id)?;
        let kind = reserved.kind.as_str();
        tracing::info!(
            target: LOG_TARGET,
            event_name = "codes.shown",
            kind,
            count = reserved.frames.len(),
            bytes = reserved.size,
            "Salida mostrada como códigos; no se ha escrito un archivo"
        );
        self.focus.current = Some(id);
        self.focus.ticket.withdraw();
        self.display.notice = Some(Notice::CodesShown);
        self.display.screen = Screen::Codes {
            kind: reserved.kind.into(),
            bytes: reserved.size,
            frames: reserved.frames.iter().map(CodeMatrix::from).collect(),
        };
        Ok(())
    }
    pub(super) fn codes_done(&mut self) -> Result<(), Failure> {
        if !matches!(self.display.screen, Screen::Codes { .. }) {
            return Err(fail(UI_STATE, Refusal::NoCodes));
        }
        self.display.notice = Some(Notice::CodesWithdrawn);
        self.open_case(self.id()?)
    }
    /// Abre el lector sobre la pantalla que haya, sin tocarla ni retirar
    /// la vista de consentimiento que estuviera a la espera. Antes comprueba
    /// que el expediente abierto del lector admite intercambios, y eso sí
    /// lee el almacén ([`Controller::require_exchange`]): si no responde, el
    /// lector no se abre y la pantalla sigue como estaba. Cerrarlo sin
    /// completar un envío devuelve exactamente a lo que la persona tenía
    /// delante; solo un envío completo lo sustituye, igual que un archivo
    /// elegido en el diálogo.
    pub(super) fn scan_start(&mut self) -> Result<(), Failure> {
        self.require_exchange()?;
        let behind = match self.scan.take() {
            // Ya estaba abierto: empieza de nuevo sobre la misma pantalla.
            Some(reader) => reader.behind,
            None => std::mem::replace(&mut self.display.screen, EMPTY_SCAN),
        };
        self.scan = Some(Reader {
            scan: Scan::new(),
            behind,
        });
        tracing::info!(
            target: LOG_TARGET,
            event_name = "codes.scan_started",
            mode = self.session.mode_token(),
            "Lector de códigos abierto"
        );
        self.display.notice = Some(Notice::ScanStarted);
        self.display.screen = EMPTY_SCAN;
        Ok(())
    }
    /// Cierra el lector sin completar un envío. Sin lector abierto no hay
    /// nada que cerrar ni que decir: la orden puede llegar tarde, cuando un
    /// envío completo u otra acción ya lo cerraron, y entonces no se rechaza
    /// ni se anuncia una cancelación que no ha ocurrido.
    pub(super) fn scan_cancel(&mut self) -> Result<(), Failure> {
        if self.scan.is_some() {
            tracing::info!(
                target: LOG_TARGET,
                event_name = "codes.scan_cancelled",
                "Lector de códigos cerrado sin completar un envío"
            );
            self.display.notice = Some(Notice::ScanCancelled);
            self.leave_scan();
        }
        Ok(())
    }
    /// Cierra el lector, si está abierto, y repone la pantalla que tapaba.
    fn leave_scan(&mut self) {
        if let Some(reader) = self.scan.take() {
            self.display.screen = reader.behind;
        }
    }
    /// Una imagen de la cámara: busca códigos, incorpora las tramas y, con el
    /// envío completo, lo abre igual que un archivo elegido en el diálogo.
    pub(super) fn scan_frame(&mut self, frame: &ScanFrame) -> Result<(), Failure> {
        let Some(reader) = self.scan.as_mut() else {
            return Err(fail(UI_STATE, Refusal::ReopenScanner));
        };
        let luma = decode_luma(&frame.luma)?;
        let reading = reader
            .scan
            .image(&*self.adapters.codes, frame.width, frame.height, &luma)?;
        match reading {
            Reading::Nothing => Ok(()),
            Reading::Partial { received, total } => {
                self.display.screen = Screen::Scan { received, total };
                Ok(())
            }
            Reading::Rejected {
                error,
                received,
                total,
            } => {
                self.display.screen = Screen::Scan { received, total };
                Err(error.into())
            }
            Reading::Complete(bytes) => self.finish_scan(bytes),
        }
    }
    /// Envío completo: cierra la cámara y pasa a la comprobación habitual.
    fn finish_scan(&mut self, bytes: Vec<u8>) -> Result<(), Failure> {
        tracing::info!(
            target: LOG_TARGET,
            event_name = "codes.received",
            bytes = bytes.len(),
            "Envío por códigos completo; pasa a la comprobación habitual"
        );
        self.display.notice = Some(Notice::ScanDone);
        self.leave_scan();
        self.open_exchange(bytes)
    }
}
