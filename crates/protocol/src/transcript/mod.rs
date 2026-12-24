//! Instantánea temporal del TXT: no lee rutas, no escribe archivos ni registra contenido.
mod calendar;
mod error;
mod markers;
mod range;
mod record;
mod telegram;
mod whatsapp;

use affinidi_sd_jwt::{SdHasher, Sha256Hasher};

pub use crate::limits::{INPUT_LIMIT, LINE_LIMIT, PARTICIPANT_LIMIT, RECORD_LIMIT};
pub use error::ImportError;
use error::Rejection;
pub use range::{Confirmations, RangeReview};
pub use record::{DateOrder, Profile, Record, Warning};

/// Destino de los eventos de todo el importador: los submódulos emiten con
/// él para que `component` siga siendo `transcript`.
const LOG_TARGET: &str = module_path!();

/// Conversación importada en memoria, mientras la persona la revisa.
pub struct ImportSession {
    /// Huella del archivo leído: ata cada revisión de tramo a la
    /// conversación de la que salió. No sale de la memoria ni del dominio.
    id: String,
    /// Cambios hechos desde que se leyó el archivo.
    revision: u64,
    profile: Profile,
    records: Vec<Record>,
    last_range: Option<(usize, usize)>,
    order: Option<DateOrder>,
    order_by_person: bool,
}

impl ImportSession {
    /// TXT de «Exportar chat» de WhatsApp.
    pub fn parse(bytes: &[u8]) -> Result<Self, ImportError> {
        Self::logged(bytes, |bytes| {
            let export = whatsapp::parse(bytes)?;
            Ok(Self::new(
                bytes,
                export.profile,
                export.records,
                export.order,
            ))
        })
    }
    /// `result.json` de un chat exportado con Telegram Desktop.
    pub fn parse_telegram(bytes: &[u8]) -> Result<Self, ImportError> {
        Self::logged(bytes, |bytes| {
            Ok(Self::new(
                bytes,
                Profile::Telegram,
                telegram::parse(bytes)?,
                Some(DateOrder::YearFirst),
            ))
        })
    }
    fn new(bytes: &[u8], profile: Profile, records: Vec<Record>, order: Option<DateOrder>) -> Self {
        Self {
            id: Sha256Hasher.hash_b64(bytes),
            revision: 0,
            profile,
            records,
            last_range: None,
            order,
            order_by_person: false,
        }
    }
    fn logged(
        bytes: &[u8],
        read: impl FnOnce(&[u8]) -> Result<Self, Rejection>,
    ) -> Result<Self, ImportError> {
        // Solo recuentos: ni índices, ni cabeceras, ni etiquetas, ni texto.
        match read(bytes) {
            Ok(session) => {
                tracing::info!(
                    event_name = "import.parsed",
                    bytes = bytes.len(),
                    profile = session.profile.token(),
                    entries = session.records.len(),
                    warnings = session
                        .records
                        .iter()
                        .map(|r| r.warnings.len())
                        .sum::<usize>(),
                    pending = session.order.is_none(),
                    "Exportación leída"
                );
                Ok(session)
            }
            Err(rejection) => {
                let error = rejection.error();
                tracing::warn!(
                    event_name = "import.rejected",
                    error_code = error.code(),
                    reason = rejection.reason(),
                    bytes = bytes.len(),
                    "Exportación rechazada"
                );
                Err(error)
            }
        }
    }
    /// Orden de fecha en uso. `None` mientras el archivo no lo demuestre y la
    /// persona no lo haya indicado.
    pub fn date_order(&self) -> Option<DateOrder> {
        self.order
    }
    /// `true` si el orden lo indicó la persona y no el propio archivo.
    pub fn date_order_by_person(&self) -> bool {
        self.order_by_person
    }
    /// Los dos primeros campos de una fecha del archivo cuyo orden hay que
    /// preguntar. Solo para la sesión local.
    pub fn date_question(&self) -> Option<(u16, u16)> {
        if self.order.is_some() && !self.order_by_person {
            return None;
        }
        calendar::undecided_date(&self.records)
    }
    /// Respuesta de la persona cuando el archivo no demuestra el orden.
    /// Solo puede elegir entre día o mes primero: el año primero no es
    /// ambiguo y lo demuestra el archivo.
    pub fn set_date_order(&mut self, order: DateOrder) -> Result<(), ImportError> {
        if order == DateOrder::YearFirst {
            return Err(ImportError::DateOrder);
        }
        if self.order.is_some() && !self.order_by_person {
            tracing::warn!(
                event_name = "import.date_order_rejected",
                error_code = ImportError::DateOrder.code(),
                "El orden de fecha ya lo fija el archivo"
            );
            return Err(ImportError::DateOrder);
        }
        // Antes de cambiar nada: si alguna fecha no existiera con este
        // orden, la conversación queda como estaba. La lectura ya rechaza
        // los campos a cero y, sin un campo mayor que 12, cualquier orden da
        // fechas válidas; la comprobación no depende de que eso siga así.
        calendar::check_calendar(&mut self.records, order, true).map_err(Rejection::error)?;
        self.order = Some(order);
        self.order_by_person = true;
        self.revision += 1;
        self.last_range = None;
        tracing::info!(
            event_name = "import.date_order_set",
            revision = self.revision,
            "Orden de fecha indicado por la persona"
        );
        Ok(())
    }
    /// Fuente detectada de la conversación.
    pub fn profile(&self) -> Profile {
        self.profile
    }
    /// Todos los registros, en el orden del archivo.
    pub fn records(&self) -> &[Record] {
        &self.records
    }
}

/// Carácter que no se ve o que cambia el sentido de la lectura: espacios de
/// ancho cero, marcas y aislantes de dirección y la marca de orden de bytes.
/// Es la única definición: de ella salen el aviso del importador y el texto
/// que la revisión enseña con códigos.
fn is_invisible(character: char) -> bool {
    matches!(character, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{feff}')
}
fn invisible(text: &str) -> bool {
    text.chars().any(is_invisible)
}

/// Trozo de un texto en el que los caracteres invisibles están señalados.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fragment {
    /// Texto que se ve tal cual.
    Visible(String),
    /// Un carácter invisible, que quien lo enseñe debe nombrar.
    Invisible(char),
}

/// Parte `text` en trozos que se ven y caracteres invisibles, en orden. Unidos
/// de nuevo dan el texto original.
pub fn fragments(text: &str) -> Vec<Fragment> {
    let mut parts = Vec::new();
    let mut visible = String::new();
    for character in text.chars() {
        if is_invisible(character) {
            if !visible.is_empty() {
                parts.push(Fragment::Visible(std::mem::take(&mut visible)));
            }
            parts.push(Fragment::Invisible(character));
        } else {
            visible.push(character);
        }
    }
    if !visible.is_empty() {
        parts.push(Fragment::Visible(visible));
    }
    parts
}
/// Marcas de dirección que WhatsApp añade alrededor de nombres y teléfonos.
fn direction_mark(c: char) -> bool {
    matches!(c, '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
}
/// Extremo que no cuenta como parte de una etiqueta.
fn label_edge(c: char) -> bool {
    c.is_whitespace() || direction_mark(c)
}
/// Valida tamaño y codificación y unifica los saltos de línea.
fn decode(bytes: &[u8]) -> Result<String, Rejection> {
    if bytes.len() > INPUT_LIMIT {
        return Err(Rejection::Size);
    }
    let text = std::str::from_utf8(bytes).map_err(|_| Rejection::Encoding)?;
    if text.contains('\0') {
        return Err(Rejection::Nul);
    }
    let text = text
        .strip_prefix('\u{feff}')
        .unwrap_or(text)
        .replace("\r\n", "\n");
    if text.contains('\r') {
        return Err(Rejection::CarriageReturn);
    }
    Ok(text)
}

#[cfg(test)]
mod tests;
