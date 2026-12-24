//! Sesión de verificación: lo que la interfaz móvil puede pedir y lo que
//! recibe. Todas las reglas son las del dominio; aquí solo se eligen las
//! proyecciones que cruzan a la interfaz. Ninguna lleva texto redactado: cada
//! rechazo o aviso viaja como código estable y sus cifras, y la interfaz lo
//! escribe en el idioma de la persona con sus recursos.
#![forbid(unsafe_code)]
use sealedlines_app::codes::{Reading, Scan as Reader};
use sealedlines_protocol::{
    Comparison, DELIVERY_LIMIT, Envelope, Error, Operation, ViewerCase, VisibleLine,
    codes::{self, CodeError},
    shown::{Fragment, code, fragments},
    verify_initial,
};
use sealedlines_qr::QrCodes;
use serde::Serialize;

/// Bytes que la interfaz lee de un archivo como máximo: uno más que el
/// límite del formato, para que el exceso lo rechace el dominio.
pub(crate) const FILE_LIMIT: usize = DELIVERY_LIMIT + 1;
/// Píxeles que admite el lector de códigos en una imagen de cámara.
pub(crate) const PIXEL_LIMIT: usize = codes::MAX_PIXELS;

/// Trozo de un texto revelado: lo que se ve tal cual o el código de un
/// carácter que no se ve o que cambia el orden de lectura. La interfaz pinta
/// los trozos; el carácter señalado no cruza nunca.
#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Segment {
    /// Texto que se ve tal cual.
    Text(String),
    /// Código Unicode del carácter señalado, como `U+202E`.
    Code(String),
}
impl Segment {
    /// `text` partido en trozos, en orden.
    pub(crate) fn split(text: &str) -> Vec<Self> {
        fragments(text)
            .into_iter()
            .map(|fragment| match fragment {
                Fragment::Visible(text) => Self::Text(text),
                Fragment::Invisible(character) => Self::Code(code(character)),
            })
            .collect()
    }
}

/// Posición de un recibo tal como se enseña.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub(crate) struct Line {
    /// Posición en el recibo, desde 1.
    position: u16,
    /// Alias del participante, si la posición está revelada.
    #[serde(skip_serializing_if = "Option::is_none")]
    alias: Option<Vec<Segment>>,
    /// Texto del mensaje, si la posición está revelada.
    #[serde(skip_serializing_if = "Option::is_none")]
    text: Option<Vec<Segment>>,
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
                alias: Some(Segment::split(&alias)),
                text: Some(Segment::split(&text)),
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
    /// Archivo legible que esta aplicación no comprueba por sí sola: una
    /// ampliación suelta o una petición. La interfaz lo explica en su idioma.
    Unsupported {
        /// Clase de archivo: `grant` o `request`.
        kind: &'static str,
    },
    /// El dominio rechaza el archivo.
    Rejected {
        /// Código estable del rechazo: la clave del texto en la interfaz.
        code: &'static str,
    },
}
impl Report {
    /// Rechazo del verificador del dominio.
    fn rejected(error: Error) -> Self {
        Self::Rejected { code: error.code() }
    }
    /// Archivo que solo tiene sentido dentro de un expediente.
    fn unsupported(operation: Operation) -> Self {
        Self::Unsupported {
            kind: operation.as_str(),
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
        /// Código estable del aviso: la clave del texto en la interfaz.
        code: &'static str,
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
        Self::Notice { code: error.code() }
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
        /// Código estable del rechazo: la clave del texto en la interfaz.
        code: &'static str,
    },
    /// No hay ningún recibo comprobado con el que cotejar.
    Unavailable,
}

/// Lectura en curso y, si lo hay, el recibo comprobado. Solo en memoria.
#[derive(Default)]
pub(crate) struct Session {
    /// Lectura con la cámara en curso.
    reader: Reader,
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
        // El mismo caso de uso que el escritorio, con el mismo lector.
        match self.reader.image(&QrCodes, width, height, luma) {
            Ok(Reading::Nothing) => Scan::Idle,
            Ok(Reading::Partial { received, total }) => Scan::Partial { received, total },
            Ok(Reading::Complete(bytes)) => Scan::Complete {
                report: self.open(&bytes),
            },
            Ok(Reading::Rejected { error, .. }) | Err(error) => Scan::notice(error),
        }
    }
    /// Coteja la referencia dictada con la del recibo comprobado.
    pub(crate) fn compare(&mut self, reference: &str) -> Compared {
        let Some(case) = self.case.as_mut() else {
            return Compared::Unavailable;
        };
        match case.compare_receipt(reference) {
            Comparison::Matched => Compared::Matched,
            Comparison::Mismatch | Comparison::Pending => Compared::Mismatch {
                code: Error::CompareMismatch.code(),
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
            .map(ViewerCase::open)
            .map_err(Report::rejected),
        // Una ampliación suelta no se puede comprobar sin el expediente que la
        // pidió, y una petición no contiene ningún recibo.
        kind @ (Operation::Grant | Operation::Request) => Err(Report::unsupported(kind)),
    }
}

#[cfg(test)]
mod tests;
