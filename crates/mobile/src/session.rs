//! Sesión de verificación: lo que la interfaz móvil puede pedir y lo que
//! recibe. Todas las reglas son las del dominio; aquí solo se eligen las
//! proyecciones que cruzan a la interfaz.
#![forbid(unsafe_code)]
use sealedlines_protocol::{
    DELIVERY_LIMIT, Envelope, Error, Operation, ViewerCase, VisibleLine,
    codes::{self, Assembler, CodeError, Progress},
    verify_initial,
};
use serde::Serialize;

/// Bytes que la interfaz lee de un archivo como máximo: uno más que el
/// límite del formato, para que el exceso lo rechace el dominio.
pub(crate) const FILE_LIMIT: usize = DELIVERY_LIMIT + 1;
/// Píxeles que admite el lector de códigos en una imagen de cámara.
pub(crate) const PIXEL_LIMIT: usize = codes::MAX_PIXELS;

/// Posición de un recibo tal como se enseña.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub(crate) struct Line {
    /// Posición en el recibo, desde 1.
    position: u16,
    /// Alias del participante, si la posición está revelada.
    #[serde(skip_serializing_if = "Option::is_none")]
    alias: Option<String>,
    /// Texto del mensaje, si la posición está revelada.
    #[serde(skip_serializing_if = "Option::is_none")]
    text: Option<String>,
}
impl From<VisibleLine> for Line {
    fn from(line: VisibleLine) -> Self {
        match line {
            VisibleLine::Private { position } => Self {
                position,
                alias: None,
                text: None,
            },
            VisibleLine::Revealed {
                position,
                alias,
                text,
            } => Self {
                position,
                alias: Some(alias),
                text: Some(text),
            },
        }
    }
}

/// Veredicto sobre un archivo de intercambio.
#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub(crate) enum Report {
    /// Entrega inicial con las dos firmas comprobadas.
    Verified {
        /// Referencia del recibo, para cotejarla con la fuente.
        #[serde(rename = "receiptId")]
        receipt_id: String,
        /// Todas las posiciones del recibo, reveladas o privadas.
        lines: Vec<Line>,
    },
    /// Archivo legible que esta aplicación no comprueba por sí sola.
    Unsupported {
        /// Clase de archivo: `grant` o `request`.
        kind: &'static str,
        /// Explicación para la persona.
        message: &'static str,
    },
    /// El dominio rechaza el archivo.
    Rejected {
        /// Código estable del rechazo.
        code: &'static str,
        /// Texto del rechazo.
        message: String,
    },
}
impl Report {
    /// Rechazo del verificador del dominio.
    fn rejected(error: Error) -> Self {
        Self::Rejected {
            code: error.code(),
            message: error.to_string(),
        }
    }
    /// Archivo que solo tiene sentido dentro de un expediente.
    fn unsupported(operation: Operation, message: &'static str) -> Self {
        Self::Unsupported {
            kind: operation.as_str(),
            message,
        }
    }
}

/// Estado de la lectura con la cámara tras analizar una imagen.
#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub(crate) enum Scan {
    /// La imagen no contiene ningún código.
    Idle,
    /// Faltan tramas.
    Partial {
        /// Tramas distintas ya leídas.
        received: usize,
        /// Tramas del envío.
        total: usize,
    },
    /// Código o imagen que no se puede usar; la lectura sigue.
    Notice {
        /// Código estable del aviso.
        code: &'static str,
        /// Texto del aviso.
        message: String,
    },
    /// Envío completo: el veredicto de los bytes recompuestos.
    Complete {
        /// Veredicto del archivo recompuesto.
        report: Report,
    },
}
impl Scan {
    /// Aviso de un código o una imagen que no sirve.
    fn notice(error: CodeError) -> Self {
        Self::Notice {
            code: error.code(),
            message: error.to_string(),
        }
    }
}

/// Resultado de cotejar la referencia dictada por la fuente.
#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub(crate) enum Compared {
    /// La referencia dictada es la del recibo.
    Matched,
    /// La referencia dictada es otra.
    Mismatch {
        /// Texto del rechazo.
        message: String,
    },
    /// No hay ningún recibo comprobado con el que cotejar.
    Unavailable,
}

/// Ampliación suelta: sin el expediente que la pidió no se puede comprobar.
const GRANT_ALONE: &str = "Este archivo es una ampliación. Solo se puede comprobar en el expediente de escritorio que hizo la petición";
/// Petición: no contiene ningún recibo.
const REQUEST_ALONE: &str =
    "Este archivo es una petición de contexto. No contiene ningún recibo que comprobar";

/// Lectura en curso y, si lo hay, el recibo comprobado. Solo en memoria.
#[derive(Default)]
pub(crate) struct Session {
    /// Tramas leídas con la cámara.
    assembler: Assembler,
    /// Expediente efímero del último recibo comprobado.
    case: Option<ViewerCase>,
}
impl Session {
    /// Comprueba un archivo de intercambio y olvida lo anterior.
    pub(crate) fn open(&mut self, bytes: &[u8]) -> Report {
        *self = Self::default();
        match examine(bytes) {
            Ok(case) => {
                let report = Report::Verified {
                    receipt_id: case.receipt_id().to_owned(),
                    lines: case.visible_lines().into_iter().map(Line::from).collect(),
                };
                self.case = Some(case);
                report
            }
            Err(report) => report,
        }
    }
    /// Busca códigos en una imagen de luminancia y los incorpora al envío.
    /// Con el envío completo devuelve el veredicto de sus bytes.
    pub(crate) fn scan(&mut self, width: i64, height: i64, luma: &[u8]) -> Scan {
        let (Ok(width), Ok(height)) = (usize::try_from(width), usize::try_from(height)) else {
            return Scan::notice(CodeError::Image);
        };
        let contents = match codes::read_image(width, height, luma) {
            Ok(contents) => contents,
            Err(error) => return Scan::notice(error),
        };
        let mut outcome = Scan::Idle;
        for content in contents {
            match self.assembler.push(&content) {
                Ok(Progress::Complete(bytes)) => {
                    return Scan::Complete {
                        report: self.open(&bytes),
                    };
                }
                Ok(Progress::Partial { received, total }) => {
                    outcome = Scan::Partial { received, total };
                }
                Err(error) if outcome == Scan::Idle => outcome = Scan::notice(error),
                Err(_) => {}
            }
        }
        outcome
    }
    /// Coteja la referencia dictada con la del recibo comprobado.
    pub(crate) fn compare(&mut self, reference: &str) -> Compared {
        let Some(case) = self.case.as_mut() else {
            return Compared::Unavailable;
        };
        match case.compare_receipt(reference.trim()) {
            Ok(()) => Compared::Matched,
            Err(error) => Compared::Mismatch {
                message: error.to_string(),
            },
        }
    }
}

/// Expediente efímero de una entrega inicial comprobada, o el motivo por el
/// que el archivo no lo es.
fn examine(bytes: &[u8]) -> Result<ViewerCase, Report> {
    let envelope = Envelope::read(bytes).map_err(Report::rejected)?;
    match envelope.kind() {
        Operation::Initial => verify_initial(bytes)
            .and_then(ViewerCase::open)
            .map_err(Report::rejected),
        kind @ Operation::Grant => Err(Report::unsupported(kind, GRANT_ALONE)),
        kind @ Operation::Request => Err(Report::unsupported(kind, REQUEST_ALONE)),
    }
}

#[cfg(test)]
mod tests;
