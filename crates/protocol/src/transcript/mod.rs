//! Instantánea temporal del TXT: no lee rutas, no escribe archivos ni registra contenido.
mod markers;
mod range;
mod telegram;
mod whatsapp;

use crate::{entropy, limits::TEXT_LIMIT};

pub use crate::limits::INPUT_LIMIT;
pub use range::{Confirmations, RangeReview};

/// Destino de los eventos de todo el importador: los submódulos emiten con
/// él para que `component` siga siendo `transcript`.
const LOG_TARGET: &str = module_path!();

/// Motivo por el que una conversación exportada o un tramo no se aceptan.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImportError {
    Input,
    Size,
    Encoding,
    Header,
    Count,
    Range,
    Barrier,
    Participants,
    Review,
    DateOrder,
    Json,
}
impl ImportError {
    /// Código estable del fallo para el diagnóstico y la interfaz.
    pub fn code(self) -> &'static str {
        match self {
            Self::Input => "IMP_INPUT",
            Self::Size => "IMP_SIZE",
            Self::Encoding => "IMP_ENCODING",
            Self::Header => "IMP_HEADER",
            Self::Count => "IMP_COUNT",
            Self::Range => "IMP_RANGE",
            Self::Barrier => "IMP_BARRIER",
            Self::Participants => "IMP_PARTICIPANTS",
            Self::Review => "IMP_REVIEW",
            Self::DateOrder => "IMP_DATE_ORDER",
            Self::Json => "IMP_JSON",
        }
    }
    /// Frase fija en castellano para la interfaz. No cita el archivo.
    pub fn message(self) -> &'static str {
        match self {
            Self::Input => "No se ha podido abrir ese archivo. Elige un archivo de conversación",
            Self::Size => "El archivo supera el tamaño máximo de 10 MiB. No se ha leído una parte",
            Self::Encoding => "El archivo no es texto UTF-8 legible",
            Self::Header => "El archivo no tiene el formato de una conversación exportada",
            Self::Count => "El archivo tiene más de 50 000 registros",
            Self::Range => "Elige un tramo continuo de 1 a 256 mensajes dentro del archivo",
            Self::Barrier => {
                "El tramo cruza un evento, un adjunto o un mensaje no apto. Elige otros extremos"
            }
            Self::Participants => "El tramo tiene más de 26 participantes. Elige uno menor",
            Self::Review => "La revisión ha cambiado. Vuelve a revisar el tramo",
            Self::DateOrder => {
                "Indica antes si las fechas del archivo empiezan por el día o el mes"
            }
            Self::Json => "El archivo no es la exportación de un chat de Telegram",
        }
    }
}
impl std::fmt::Display for ImportError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.message())
    }
}
impl std::error::Error for ImportError {}

/// Aplicación y plataforma que exportó la conversación.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Profile {
    Android,
    Ios,
    Telegram,
}
impl Profile {
    /// Nombre fijo para diagnóstico y para la interfaz.
    pub fn token(self) -> &'static str {
        match self {
            Self::Android => "android",
            Self::Ios => "ios",
            Self::Telegram => "telegram",
        }
    }
    /// Si los registros citan líneas del archivo: un TXT las tiene; el JSON
    /// de Telegram numera mensajes, no líneas.
    pub fn cites_lines(self) -> bool {
        match self {
            Self::Android | Self::Ios => true,
            Self::Telegram => false,
        }
    }
}
/// Orden de los campos de fecha en las cabeceras de un TXT.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DateOrder {
    DayMonth,
    MonthDay,
    YearFirst,
}
impl DateOrder {
    /// Palabra fija para el diagnóstico.
    pub fn token(self) -> &'static str {
        match self {
            Self::DayMonth => "day_month",
            Self::MonthDay => "month_day",
            Self::YearFirst => "year_first",
        }
    }
}
/// Aviso de revisión de un tramo que la persona debe aceptar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Warning {
    Continuation,
    AmbiguousDate,
    ClockBackwards,
    MultipleDelimiters,
    Invisible,
    SimilarLabels,
    Edited,
    Forwarded,
}

/// Un mensaje de la conversación importada, con sus líneas de origen.
pub struct Record {
    pub first_line: usize,
    pub last_line: usize,
    pub header: String,
    pub label: Option<String>,
    pub text: String,
    pub warnings: Vec<Warning>,
    manual_barrier: bool,
    /// Identidad estable de la fuente, si la hay, para no fusionar homónimos.
    identity: Option<String>,
    stamp: Option<whatsapp::Stamp>,
}
impl Record {
    /// Si este registro no puede entrar en un tramo y lo corta.
    pub fn is_barrier(&self) -> bool {
        self.manual_barrier
            || self.label.is_none()
            || self.text.trim().is_empty()
            || self.text.len() > TEXT_LIMIT
            || markers::is_barrier(&self.text)
    }
}
/// Conversación importada en memoria, mientras la persona la revisa.
pub struct ImportSession {
    /// Identificador de la sesión: ata cada revisión de tramo a su origen.
    id: String,
    /// Cambios hechos desde que se leyó el archivo.
    revision: u64,
    profile: Profile,
    records: Vec<Record>,
    last_range: Option<(usize, usize)>,
    order: Option<DateOrder>,
    order_by_person: bool,
}

/// Comprobación que falló al leer un archivo. Cada una fija el error que ve
/// la persona y el motivo que queda en el registro, sin citar el contenido.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Rejection {
    Size,
    Encoding,
    Nul,
    CarriageReturn,
    Control,
    Date,
    MixedProfiles,
    Header,
    OrphanLine,
    NoHeader,
    DateOrder,
    Count,
    Depth,
    Json,
    AccountExport,
    NotChat,
    NoMessages,
}
impl Rejection {
    fn error(self) -> ImportError {
        match self {
            Self::Size => ImportError::Size,
            Self::Encoding | Self::Nul | Self::CarriageReturn | Self::Control => {
                ImportError::Encoding
            }
            Self::Date
            | Self::MixedProfiles
            | Self::Header
            | Self::OrphanLine
            | Self::NoHeader
            | Self::DateOrder => ImportError::Header,
            Self::Count => ImportError::Count,
            Self::Depth | Self::Json | Self::AccountExport | Self::NotChat | Self::NoMessages => {
                ImportError::Json
            }
        }
    }
    /// Nombre fijo de la comprobación para el campo `reason` del registro.
    fn reason(self) -> &'static str {
        match self {
            Self::Size => "size",
            Self::Encoding => "encoding",
            Self::Nul => "nul",
            Self::CarriageReturn => "carriage_return",
            Self::Control => "control",
            Self::Date => "date",
            Self::MixedProfiles => "mixed_profiles",
            Self::Header => "header",
            Self::OrphanLine => "orphan_line",
            Self::NoHeader | Self::NoMessages => "empty",
            Self::DateOrder => "date_order",
            Self::Count => "count",
            Self::Depth => "depth",
            Self::Json => "json",
            Self::AccountExport => "account_export",
            Self::NotChat => "not_chat",
        }
    }
}

impl ImportSession {
    /// TXT de «Exportar chat» de WhatsApp.
    pub fn parse(bytes: &[u8]) -> Result<Self, ImportError> {
        Self::logged(bytes, |bytes| {
            let export = whatsapp::parse(bytes)?;
            Ok(Self::new(export.profile, export.records, export.order))
        })
    }
    /// `result.json` de un chat exportado con Telegram Desktop.
    pub fn parse_telegram(bytes: &[u8]) -> Result<Self, ImportError> {
        Self::logged(bytes, |bytes| {
            Ok(Self::new(
                Profile::Telegram,
                telegram::parse(bytes)?,
                Some(DateOrder::YearFirst),
            ))
        })
    }
    fn new(profile: Profile, records: Vec<Record>, order: Option<DateOrder>) -> Self {
        Self {
            id: entropy::identifier(),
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
        let started = crate::metrics::start();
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
                    duration_ms = started.elapsed_ms(),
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
                    duration_ms = started.elapsed_ms(),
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
        whatsapp::undecided_date(&self.records)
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
        self.order = Some(order);
        self.order_by_person = true;
        self.revision += 1;
        self.last_range = None;
        // Con ambos campos hasta 12 cualquier orden da fechas válidas.
        whatsapp::check_calendar(&mut self.records, order, true).map_err(Rejection::error)?;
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

fn invisible(text: &str) -> bool {
    text.chars().any(|c| matches!(c, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{feff}'))
}
/// Marcas de dirección que WhatsApp añade alrededor de nombres y teléfonos.
fn direction_mark(c: char) -> bool {
    matches!(c, '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
}
/// Extremo que no cuenta como parte de una etiqueta.
fn label_edge(c: char) -> bool {
    c.is_whitespace() || direction_mark(c)
}
fn valid_date(day: u16, month: u16, year: u16) -> bool {
    let leap = year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400));
    let days = match month {
        2 if leap => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        _ => 0,
    };
    year > 0 && day > 0 && day <= days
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
