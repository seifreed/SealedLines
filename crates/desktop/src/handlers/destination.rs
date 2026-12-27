//! Por dónde sale una salida: lo que la persona contestó al diálogo de
//! guardar y lo que se hace cuando no hay destino.
use super::super::{
    LOG_TARGET,
    controller::Controller,
    failure::{Failure, UI_INPUT, fail},
    view::{Notice, Refusal},
};
use sealedlines_app::{self as app, Output};
use std::path::PathBuf;

/// Por dónde sale una salida, ya resuelto: códigos en pantalla o el archivo
/// nuevo que la persona eligió.
pub(super) enum Destination {
    /// Códigos en pantalla, sin archivo.
    Codes,
    /// Archivo de intercambio en esta ruta, que no existía al elegirla.
    File(PathBuf),
}
impl Destination {
    /// El medio tal como lo piden los casos de uso.
    pub(super) fn output(&self) -> Output<'_> {
        match self {
            Self::Codes => Output::Codes,
            Self::File(path) => Output::File(path),
        }
    }
}

/// Lo que resultó de preguntar por dónde sale una salida.
pub(super) enum Asked {
    /// Hay destino.
    To(Destination),
    /// No lo hay.
    Not(Unanswered),
}

/// Por qué una salida se quedó sin destino.
pub(super) enum Unanswered {
    /// La persona cerró el diálogo sin elegir.
    Cancelled,
    /// Eligió un archivo que ya existe: no se sustituye.
    Taken,
}

/// El archivo elegido ya existe y no se sustituye.
pub(super) fn destination_taken() -> Failure {
    fail(UI_INPUT, Refusal::DestinationTaken)
}
impl Controller {
    /// Lo que la persona contestó al diálogo de guardar. El diálogo del
    /// sistema ofrece reemplazar un archivo existente y una salida nunca
    /// sustituye nada: se detecta aquí, antes de firmar o reservar, para
    /// decirlo en vez de dejar una salida pendiente.
    pub(super) fn asked(&self, chosen: Option<PathBuf>) -> Asked {
        match chosen {
            None => Asked::Not(Unanswered::Cancelled),
            Some(path) if app::destination_taken(&*self.adapters.files, &path) => {
                Asked::Not(Unanswered::Taken)
            }
            Some(path) => Asked::To(Destination::File(path)),
        }
    }
    /// La persona cerró el diálogo sin elegir dónde guardar: se anota y se
    /// dice. Es lo único de una exportación que nadie más ve.
    pub(super) fn export_cancelled(&mut self) {
        tracing::info!(
            target: LOG_TARGET,
            event_name = "delivery.export_cancelled",
            "Exportación cancelada; no se ha creado un archivo"
        );
        self.display.notice = Some(Notice::ExportCancelled);
    }
    /// La persona cerró el diálogo de guardar una salida que no se pierde
    /// por ello (la entrega inicial, una repetición o una petición): se dice
    /// y se vuelve a aquello de lo que salió, sin comprometer nada. La
    /// cancelación no llega a los casos de uso: solo la conoce quien pregunta.
    fn cancel_export(&mut self) -> Result<(), Failure> {
        self.export_cancelled();
        self.back_from_review()
    }
    /// El destino de una salida que no se pierde por quedarse sin él, o
    /// `None` si la persona cerró el diálogo: entonces ya se ha dicho y se
    /// ha vuelto a aquello de lo que salió. Un archivo que ya existe se
    /// rechaza con su motivo.
    pub(super) fn destination_or_back(
        &mut self,
        asked: Asked,
    ) -> Result<Option<Destination>, Failure> {
        match asked {
            Asked::To(destination) => Ok(Some(destination)),
            Asked::Not(Unanswered::Cancelled) => self.cancel_export().map(|()| None),
            Asked::Not(Unanswered::Taken) => Err(destination_taken()),
        }
    }
}
