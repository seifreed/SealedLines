//! Códigos para la cámara del otro equipo: mostrar una salida reservada y
//! leer un envío con el lector.
use super::super::{
    LOG_TARGET,
    action::Action,
    controller::Controller,
    failure::{Failure, UI_STATE, fail},
    routing::CodesAction,
    view::Screen,
};
use sealedlines_app::{self as app, OperationId};
use sealedlines_protocol::codes::{self, Assembler, CodeError, Progress};

/// Lectura con cámara en curso. Solo existe mientras la pantalla del lector
/// está abierta; no guarda imágenes.
pub(crate) struct Scan {
    /// Tramas leídas hasta ahora.
    assembler: Assembler,
    /// Motivos de rechazo ya anotados: ninguno se repite en cada imagen.
    rejected: Vec<CodeError>,
}

/// Luminancia de una imagen, acotada antes de decodificar el base64.
fn decode_luma(luma: &str) -> Result<Vec<u8>, CodeError> {
    use base64::{Engine, prelude::BASE64_STANDARD};
    // Cuatro caracteres de base64 por cada tres bytes.
    if luma.len() > codes::MAX_PIXELS.div_ceil(3) * 4 {
        return Err(CodeError::Image);
    }
    BASE64_STANDARD.decode(luma).map_err(|_| CodeError::Image)
}

impl Controller {
    /// Cualquier acción que no sea del lector lo cierra: no sobrevive a un
    /// cambio de pantalla.
    pub(crate) fn close_reader_before(&mut self, action: &Action) -> Result<(), Failure> {
        if !action.is_polling() && !matches!(action, Action::ScanCancel {} | Action::ScanStart {}) {
            self.scan = None;
            if matches!(self.display.screen, Screen::Scan { .. }) && self.session.vault.is_some() {
                self.leave_scan()?;
            }
        }
        Ok(())
    }
    pub(crate) fn handle_codes(&mut self, action: CodesAction) -> Result<(), Failure> {
        match action {
            CodesAction::Done => self.codes_done(),
            CodesAction::ScanStart => self.scan_start(),
            CodesAction::ScanFrame {
                width,
                height,
                luma,
            } => self.scan_frame(width, height, &luma),
            CodesAction::ScanCancel => self.scan_cancel(),
        }
    }
    /// Muestra como códigos los bytes exactos de una salida ya reservada.
    pub(super) fn show_codes(
        &mut self,
        id: String,
        operation_id: &OperationId,
    ) -> Result<(), Failure> {
        let reserved = app::retry::reserved_codes(self.vault()?, &id, operation_id)?;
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
        self.focus.ticket = None;
        self.display.message = "Muestra estos códigos a la cámara del otro equipo. No se ha escrito ningún archivo y esto no confirma su recepción".into();
        self.display.screen = Screen::Codes {
            kind: reserved.kind.into(),
            bytes: reserved.size,
            frames: reserved.frames,
        };
        Ok(())
    }
    fn codes_done(&mut self) -> Result<(), Failure> {
        self.vault()?;
        if !matches!(self.display.screen, Screen::Codes { .. }) {
            return Err(fail(UI_STATE, "No hay códigos en pantalla"));
        }
        self.display.message = "Códigos retirados. La salida sigue disponible en este expediente; mostrarla no confirma su recepción".into();
        self.open_case(self.id()?)
    }
    fn scan_start(&mut self) -> Result<(), Failure> {
        self.require_exchange()?;
        self.focus.ticket = None;
        self.scan = Some(Scan {
            assembler: Assembler::new(),
            rejected: Vec::new(),
        });
        tracing::info!(
            target: LOG_TARGET,
            event_name = "codes.scan_started",
            mode = self.session.mode_token(),
            "Lector de códigos abierto"
        );
        self.display.message =
            "Apunta la cámara a los códigos del otro equipo. Las imágenes no se guardan".into();
        self.display.screen = Screen::Scan {
            received: 0,
            total: 0,
        };
        Ok(())
    }
    fn scan_cancel(&mut self) -> Result<(), Failure> {
        self.vault()?;
        if self.scan.is_some() {
            tracing::info!(
                target: LOG_TARGET,
                event_name = "codes.scan_cancelled",
                "Lector de códigos cerrado sin completar un envío"
            );
        }
        self.display.message = "Lectura cancelada. La cámara se ha cerrado".into();
        self.leave_scan()
    }
    /// Cierra el lector y vuelve al expediente abierto o a la lista.
    fn leave_scan(&mut self) -> Result<(), Failure> {
        self.scan = None;
        match self.focus.current.clone() {
            Some(id) => self.open_case(id),
            None => self.list(0),
        }
    }
    /// Una imagen de la cámara: busca códigos, incorpora las tramas y, con el
    /// envío completo, lo abre igual que un archivo elegido en el diálogo.
    fn scan_frame(&mut self, width: usize, height: usize, luma: &str) -> Result<(), Failure> {
        self.vault()?;
        if self.scan.is_none() {
            if matches!(self.display.screen, Screen::Scan { .. }) {
                self.leave_scan()?;
            }
            return Err(fail(UI_STATE, "Abre de nuevo el lector de códigos"));
        }
        let luma = decode_luma(luma)?;
        let mut rejected = None;
        for content in codes::read_image(width, height, &luma)? {
            let Some(scan) = self.scan.as_mut() else {
                break;
            };
            match scan.assembler.push(&content) {
                Ok(Progress::Partial { received, total }) => {
                    self.display.screen = Screen::Scan { received, total };
                }
                Ok(Progress::Complete(bytes)) => return self.finish_scan(bytes),
                Err(error) => {
                    if error == CodeError::Digest {
                        self.display.screen = Screen::Scan {
                            received: 0,
                            total: 0,
                        };
                    }
                    rejected = Some(error);
                }
            }
        }
        match rejected {
            Some(error) => Err(self.reject_frame(error)),
            None => Ok(()),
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
        self.display.message = "Códigos leídos. La cámara se ha cerrado".into();
        self.leave_scan()?;
        self.open_exchange(bytes)
    }
    /// Anota una vez cada motivo de rechazo y lo devuelve como fallo.
    fn reject_frame(&mut self, error: CodeError) -> Failure {
        if let Some(scan) = self.scan.as_mut()
            && !scan.rejected.contains(&error)
        {
            scan.rejected.push(error);
            tracing::warn!(
                target: LOG_TARGET,
                event_name = "codes.frame_rejected",
                error_code = error.code(),
                "Código leído y rechazado; la lectura continúa"
            );
        }
        error.into()
    }
}
