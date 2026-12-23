//! Origen de lo que se comprueba y único punto en el que se registra un
//! rechazo según ese origen.
use super::LOG_TARGET;
use crate::Error;

/// De dónde viene lo que se comprueba. Solo decide el nivel del registro,
/// nunca el resultado: un archivo ajeno rechazado es un aviso; estado propio
/// que no supera de nuevo la comprobación baja a DEBUG, porque quien lo
/// restaura deja el único evento de integridad.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Origin {
    /// Archivo o códigos que llegan de fuera.
    External,
    /// Datos que este mismo equipo guardó.
    Stored,
}

/// Qué se rechazó: fija el nombre del evento y su texto.
#[derive(Clone, Copy)]
pub(super) enum Rejected {
    /// Una comprobación de la verificación: firmas, recibo y selección.
    Verification,
    /// Una entrega válida que el expediente no puede incorporar.
    Incorporation,
}
impl Rejected {
    fn event_name(self) -> &'static str {
        match self {
            Self::Verification => "signature.rejected",
            Self::Incorporation => "delivery.rejected",
        }
    }
    fn message(self, origin: Origin) -> &'static str {
        match (self, origin) {
            (Self::Verification, Origin::Stored) => "Estado guardado rechazado en la verificación",
            (Self::Verification, Origin::External) => "Entrega rechazada en la verificación",
            (Self::Incorporation, Origin::Stored) => "Entrega guardada no incorporada al restaurar",
            (Self::Incorporation, Origin::External) => "Entrega no incorporada al expediente",
        }
    }
}

/// Lo que consta de un rechazo. Solo nombres fijos: ni identificadores ni
/// contenido.
#[derive(Clone, Copy, Default)]
pub(super) struct Evidence {
    /// Paso de la verificación que falló.
    pub(super) step: Option<&'static str>,
    /// Comprobación concreta dentro del paso.
    pub(super) reason: Option<&'static str>,
    /// Clase de fallo que informó la biblioteca de firma.
    pub(super) error_type: Option<&'static str>,
}

impl Origin {
    /// Deja constancia, una sola vez, de qué comprobación falló y devuelve el
    /// mismo error. Es el único sitio que decide el nivel: lo guardado baja a
    /// DEBUG y lo ajeno queda como aviso.
    pub(super) fn log_rejected(
        self,
        rejected: Rejected,
        evidence: Evidence,
        error: Error,
    ) -> Error {
        let Evidence {
            step,
            reason,
            error_type,
        } = evidence;
        match self {
            Self::Stored => tracing::debug!(
                target: LOG_TARGET,
                event_name = rejected.event_name(),
                error_code = error.code(),
                step,
                reason,
                error_type,
                "{}",
                rejected.message(self)
            ),
            Self::External => tracing::warn!(
                target: LOG_TARGET,
                event_name = rejected.event_name(),
                error_code = error.code(),
                step,
                reason,
                error_type,
                "{}",
                rejected.message(self)
            ),
        }
        error
    }
    /// Rechazo de un paso de la verificación.
    pub(super) fn rejected(self, step: &'static str, error: Error) -> Error {
        let evidence = Evidence {
            step: Some(step),
            ..Evidence::default()
        };
        self.log_rejected(Rejected::Verification, evidence, error)
    }
}
