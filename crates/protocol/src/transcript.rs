//! Instantánea temporal del TXT: no lee rutas, no escribe archivos ni registra contenido.
mod markers;
mod telegram;

use crate::{
    FrozenLine,
    limits::{LINE_LIMIT, TEXT_LIMIT},
    metrics::elapsed_ms,
};
use regex::Regex;
use std::{collections::BTreeMap, sync::LazyLock, time::Instant};
use unicode_normalization::UnicodeNormalization;

pub use crate::limits::INPUT_LIMIT;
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
}
/// Orden de los campos de fecha en las cabeceras de un TXT.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DateOrder {
    DayMonth,
    MonthDay,
    YearFirst,
}
impl DateOrder {
    pub fn token(self) -> &'static str {
        match self {
            Self::DayMonth => "day_month",
            Self::MonthDay => "month_day",
            Self::YearFirst => "year_first",
        }
    }
}
/// Forma sintáctica que fija la primera cabecera para todo el archivo.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Shape {
    profile: Profile,
    separator: u8,
    year_first: bool,
    comma: bool,
    meridiem: bool,
}
/// Campos de una cabecera tal como están escritos, antes de fijar el orden.
#[derive(Clone, Copy)]
struct Stamp {
    first: u16,
    second: u16,
    year: u16,
    hour: u16,
    minute: u16,
    seconds: u16,
}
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
    stamp: Option<Stamp>,
}
impl Record {
    pub fn is_barrier(&self) -> bool {
        self.manual_barrier
            || self.label.is_none()
            || self.text.trim().is_empty()
            || self.text.len() > TEXT_LIMIT
            || markers::is_barrier(&self.text)
    }
}
pub struct ImportSession {
    id: uuid::Uuid,
    revision: u64,
    profile: Profile,
    records: Vec<Record>,
    last_range: Option<(usize, usize)>,
    order: Option<DateOrder>,
    order_by_person: bool,
}
pub struct RangeReview {
    session: uuid::Uuid,
    revision: u64,
    participants: usize,
    rows: Vec<FrozenLine>,
    warnings: Vec<Warning>,
}
impl RangeReview {
    pub fn rows(&self) -> &[FrozenLine] {
        &self.rows
    }
    pub fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Fecha y hora de una cabecera. Grupos: campo 1, separador, campo 2,
/// separador, campo 3, coma, hora, minutos, segundos e indicador a. m./p. m.
const DATE_TIME: &str = r"([0-9]{1,4})([/.\-])([0-9]{1,2})([/.\-])([0-9]{1,4})(,)?[ \x{a0}\x{202f}]([0-9]{1,2}):([0-9]{2})(?::([0-9]{2}))?(?:[ \x{a0}\x{202f}]?([aApP])(?:\.[ \x{a0}\x{202f}]?[mM]\.|[mM]))?";
static ANDROID: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!(
        r"^[\x{{200e}}\x{{200f}}]{{0,2}}{DATE_TIME} - (.*)$"
    ))
    .expect("Gramática Android válida")
});
static IOS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!(
        r"^[\x{{200e}}\x{{200f}}]{{0,2}}\[{DATE_TIME}\] (.*)$"
    ))
    .expect("Gramática iOS válida")
});
static SUSPICIOUS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"^[\x{200e}\x{200f}]{0,2}\[?[0-9]{1,4}[/.-][0-9]{1,4}[/.-][0-9]{1,4}[, \x{a0}\x{202f}][ ]*[0-9]{1,4}:",
    )
    .expect("Detector de cabeceras dudosas válido")
});

/// Lee los campos de una cabecera. `None` si la línea no tiene una forma
/// admitida aunque la gramática general coincida.
fn read_header(
    profile: Profile,
    captures: &regex::Captures<'_>,
) -> Result<Option<(Shape, Stamp)>, (ImportError, &'static str)> {
    let number = |n: usize| {
        captures
            .get(n)
            .map_or("0", |c| c.as_str())
            .parse::<u16>()
            .map_err(|_| (ImportError::Header, "date"))
    };
    if captures[2] != captures[4] {
        return Ok(None);
    }
    let (one, three) = (&captures[1], &captures[5]);
    let year_first = one.len() == 4;
    if (year_first && three.len() > 2)
        || (!year_first && (one.len() > 2 || !matches!(three.len(), 2 | 4)))
    {
        return Ok(None);
    }
    let (first, second, year) = if year_first {
        (number(3)?, number(5)?, number(1)?)
    } else {
        let year = number(5)?;
        (
            number(1)?,
            number(3)?,
            if three.len() == 2 { 2000 + year } else { year },
        )
    };
    let (mut hour, minute, seconds) = (number(7)?, number(8)?, number(9)?);
    let meridiem = captures
        .get(10)
        .map(|m| m.as_str().eq_ignore_ascii_case("p"));
    if let Some(afternoon) = meridiem {
        if !(1..=12).contains(&hour) {
            return Err((ImportError::Header, "date"));
        }
        hour = hour % 12 + if afternoon { 12 } else { 0 };
    }
    if hour > 23 || minute > 59 || seconds > 59 {
        return Err((ImportError::Header, "date"));
    }
    Ok(Some((
        Shape {
            profile,
            separator: captures[2].as_bytes()[0],
            year_first,
            comma: captures.get(6).is_some(),
            meridiem: meridiem.is_some(),
        },
        Stamp {
            first,
            second,
            year,
            hour,
            minute,
            seconds,
        },
    )))
}

impl ImportSession {
    /// TXT de «Exportar chat» de WhatsApp.
    pub fn parse(bytes: &[u8]) -> Result<Self, ImportError> {
        Self::logged(bytes, Self::parse_inner)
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
            id: uuid::Uuid::new_v4(),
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
        read: impl FnOnce(&[u8]) -> Result<Self, (ImportError, &'static str)>,
    ) -> Result<Self, ImportError> {
        let started = Instant::now();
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
                    duration_ms = elapsed_ms(started),
                    "Exportación leída"
                );
                Ok(session)
            }
            Err((error, reason)) => {
                tracing::warn!(
                    event_name = "import.rejected",
                    error_code = error.code(),
                    reason,
                    bytes = bytes.len(),
                    duration_ms = elapsed_ms(started),
                    "Exportación rechazada"
                );
                Err(error)
            }
        }
    }
    /// Devuelve, junto al error, la comprobación que falló.
    fn parse_inner(bytes: &[u8]) -> Result<Self, (ImportError, &'static str)> {
        let text = decode(bytes)?;
        let text = text.strip_suffix('\n').unwrap_or(&text);
        let mut shape = None;
        let mut records: Vec<Record> = Vec::new();
        for (index, line) in text.split('\n').enumerate() {
            let header = match ANDROID.captures(line) {
                Some(captures) => read_header(Profile::Android, &captures)?.map(|h| (h, captures)),
                None => match IOS.captures(line) {
                    Some(captures) => read_header(Profile::Ios, &captures)?.map(|h| (h, captures)),
                    None => None,
                },
            };
            if let Some(((current, stamp), captures)) = header {
                if shape.is_some_and(|s| s != current) {
                    return Err((ImportError::Header, "mixed_profiles"));
                }
                shape = Some(current);
                if records.len() == 50_000 {
                    return Err((ImportError::Count, "count"));
                }
                let mut warnings = Vec::new();
                let rest = &captures[11];
                if rest.matches(": ").count() > 1 {
                    warnings.push(Warning::MultipleDelimiters);
                }
                if invisible(rest) {
                    warnings.push(Warning::Invisible);
                }
                let (label, body) = match rest.split_once(": ") {
                    Some((label, body)) if !label.trim_matches(label_edge).is_empty() => {
                        (Some(label.trim_matches(direction_mark).into()), body)
                    }
                    _ => (None, rest),
                };
                if markers::is_edited(body) {
                    warnings.push(Warning::Edited);
                }
                records.push(Record {
                    first_line: index + 1,
                    last_line: index + 1,
                    header: line[..line.len() - rest.len()].into(),
                    label,
                    text: body.into(),
                    warnings,
                    // En iOS, U+200E al inicio del cuerpo señala un aviso o
                    // marcador escrito por la aplicación, no por la persona.
                    manual_barrier: current.profile == Profile::Ios && body.starts_with('\u{200e}'),
                    identity: None,
                    stamp: Some(stamp),
                });
            } else {
                if SUSPICIOUS.is_match(line) {
                    return Err((ImportError::Header, "header"));
                }
                if let Some(record) = records.last_mut() {
                    record.text.push('\n');
                    record.text.push_str(line);
                    record.last_line = index + 1;
                    if !record.warnings.contains(&Warning::Continuation) {
                        record.warnings.push(Warning::Continuation);
                    }
                    if invisible(line) && !record.warnings.contains(&Warning::Invisible) {
                        record.warnings.push(Warning::Invisible);
                    }
                    if markers::is_edited(line) && !record.warnings.contains(&Warning::Edited) {
                        record.warnings.push(Warning::Edited);
                    }
                } else if !line.is_empty() {
                    return Err((ImportError::Header, "orphan_line"));
                }
            }
        }
        let shape = shape.ok_or((ImportError::Header, "empty"))?;
        let stamps = || records.iter().filter_map(|r| r.stamp);
        let order = if shape.year_first {
            Some(DateOrder::YearFirst)
        } else {
            // Solo decide una prueba del propio archivo: un campo mayor que 12
            // no puede ser un mes. Sin ella, decide la persona.
            match (
                stamps().any(|s| s.first > 12),
                stamps().any(|s| s.second > 12),
            ) {
                (true, true) => return Err((ImportError::Header, "date_order")),
                (true, false) => Some(DateOrder::DayMonth),
                (false, true) => Some(DateOrder::MonthDay),
                // Si ambos campos coinciden siempre, el orden no cambia nada.
                (false, false) if stamps().all(|s| s.first == s.second) => {
                    Some(DateOrder::DayMonth)
                }
                (false, false) => None,
            }
        };
        let mut session = Self::new(shape.profile, records, order);
        session.apply_order()?;
        Ok(session)
    }
    /// Valida el calendario y marca los retrocesos con el orden ya fijado.
    fn apply_order(&mut self) -> Result<(), (ImportError, &'static str)> {
        let Some(order) = self.order else {
            return Ok(());
        };
        let mut last = None;
        for record in &mut self.records {
            let Some(stamp) = record.stamp else { continue };
            let (day, month) = match order {
                DateOrder::MonthDay => (stamp.second, stamp.first),
                DateOrder::DayMonth => (stamp.first, stamp.second),
                DateOrder::YearFirst => (stamp.second, stamp.first),
            };
            if !valid_date(day, month, stamp.year) {
                return Err((ImportError::Header, "date"));
            }
            let time = (
                stamp.year,
                month,
                day,
                stamp.hour,
                stamp.minute,
                stamp.seconds,
            );
            record
                .warnings
                .retain(|w| !matches!(w, Warning::AmbiguousDate | Warning::ClockBackwards));
            if self.order_by_person && stamp.first != stamp.second {
                record.warnings.push(Warning::AmbiguousDate);
            }
            if last.is_some_and(|t| time < t) {
                record.warnings.push(Warning::ClockBackwards);
            }
            last = Some(time);
        }
        Ok(())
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
        self.records
            .iter()
            .filter_map(|r| r.stamp)
            .find(|s| s.first != s.second)
            .map(|s| (s.first, s.second))
    }
    /// Respuesta de la persona cuando el archivo no demuestra el orden.
    pub fn set_date_order(&mut self, day_first: bool) -> Result<(), ImportError> {
        if self.order.is_some() && !self.order_by_person {
            tracing::warn!(
                event_name = "import.date_order_rejected",
                error_code = ImportError::DateOrder.code(),
                "El orden de fecha ya lo fija el archivo"
            );
            return Err(ImportError::DateOrder);
        }
        self.order = Some(if day_first {
            DateOrder::DayMonth
        } else {
            DateOrder::MonthDay
        });
        self.order_by_person = true;
        self.revision += 1;
        self.last_range = None;
        // Con ambos campos hasta 12 cualquier orden da fechas válidas.
        self.apply_order().map_err(|(error, _)| error)?;
        tracing::info!(
            event_name = "import.date_order_set",
            revision = self.revision,
            "Orden de fecha indicado por la persona"
        );
        Ok(())
    }
    pub fn profile(&self) -> Profile {
        self.profile
    }
    pub fn records(&self) -> &[Record] {
        &self.records
    }
    pub fn mark_barrier(&mut self, record: usize) -> Result<(), ImportError> {
        let Some(target) = record
            .checked_sub(1)
            .and_then(|index| self.records.get_mut(index))
        else {
            tracing::warn!(
                event_name = "import.barrier_rejected",
                error_code = ImportError::Range.code(),
                "Marca de barrera fuera del archivo"
            );
            return Err(ImportError::Range);
        };
        target.manual_barrier = true;
        self.revision += 1;
        tracing::debug!(
            event_name = "import.barrier_marked",
            revision = self.revision,
            "Barrera manual marcada"
        );
        Ok(())
    }
    pub fn review_range(&mut self, start: usize, end: usize) -> Result<RangeReview, ImportError> {
        // Los extremos sitúan mensajes: solo se registran recuentos.
        match self.review_inner(start, end) {
            Ok(review) => {
                tracing::debug!(
                    event_name = "import.range_reviewed",
                    rows = review.rows.len(),
                    participants = review.participants,
                    warnings = review.warnings.len(),
                    revision = review.revision,
                    "Tramo preparado para revisión"
                );
                Ok(review)
            }
            Err(error) => {
                tracing::warn!(
                    event_name = "import.range_rejected",
                    error_code = error.code(),
                    "Tramo rechazado"
                );
                Err(error)
            }
        }
    }
    fn review_inner(&mut self, start: usize, end: usize) -> Result<RangeReview, ImportError> {
        if self.order.is_none() {
            return Err(ImportError::DateOrder);
        }
        if start == 0 || end < start || end - start >= LINE_LIMIT || end > self.records.len() {
            return Err(ImportError::Range);
        }
        if self.last_range != Some((start, end)) {
            self.revision += 1;
            self.last_range = Some((start, end));
        }
        let mut aliases = BTreeMap::new();
        let mut rows = Vec::new();
        let mut warnings = Vec::new();
        for record in &self.records[start - 1..end] {
            if record.is_barrier() {
                return Err(ImportError::Barrier);
            }
            let label = record.label.as_deref().ok_or(ImportError::Barrier)?;
            let next = aliases.len();
            let alias = *aliases
                .entry((record.identity.as_deref(), label))
                .or_insert(next);
            if alias >= 26 {
                return Err(ImportError::Participants);
            }
            rows.push(FrozenLine {
                alias: ((b'A' + alias as u8) as char).to_string(),
                text: record.text.clone(),
            });
            for warning in &record.warnings {
                if !warnings.contains(warning) {
                    warnings.push(*warning);
                }
            }
        }
        let labels: Vec<_> = aliases.keys().map(|(_, label)| label).collect();
        for (index, label) in labels.iter().enumerate() {
            if labels[index + 1..].iter().any(|other| {
                label
                    .trim()
                    .to_lowercase()
                    .nfc()
                    .eq(other.trim().to_lowercase().nfc())
            }) {
                warnings.push(Warning::SimilarLabels);
                break;
            }
        }
        Ok(RangeReview {
            session: self.id,
            revision: self.revision,
            participants: aliases.len(),
            rows,
            warnings,
        })
    }
    /// Consume la instantánea: el resultado carece de nombres, cabeceras y líneas originales.
    pub fn accept(
        self,
        review: RangeReview,
        boundaries: bool,
        participants: bool,
        warnings: bool,
    ) -> Result<Vec<FrozenLine>, ImportError> {
        if review.session != self.id
            || review.revision != self.revision
            || !boundaries
            || !participants
            || !warnings
        {
            let reason = if review.session != self.id || review.revision != self.revision {
                "stale_review"
            } else {
                "missing_confirmation"
            };
            tracing::warn!(
                event_name = "import.accept_rejected",
                error_code = ImportError::Review.code(),
                reason,
                "Revisión no aceptada"
            );
            return Err(ImportError::Review);
        }
        tracing::info!(
            event_name = "import.accepted",
            rows = review.rows.len(),
            "Tramo aceptado"
        );
        Ok(review.rows)
    }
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
fn invisible(text: &str) -> bool {
    text.chars().any(|c| matches!(c, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{feff}'))
}
/// Marcas de dirección que WhatsApp añade alrededor de nombres y teléfonos.
fn direction_mark(c: char) -> bool {
    matches!(c, '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
}
fn label_edge(c: char) -> bool {
    c.is_whitespace() || direction_mark(c)
}
/// Valida tamaño y codificación y unifica los saltos de línea.
fn decode(bytes: &[u8]) -> Result<String, (ImportError, &'static str)> {
    if bytes.len() > INPUT_LIMIT {
        return Err((ImportError::Size, "size"));
    }
    let text = std::str::from_utf8(bytes).map_err(|_| (ImportError::Encoding, "encoding"))?;
    if text.contains('\0') {
        return Err((ImportError::Encoding, "nul"));
    }
    let text = text
        .strip_prefix('\u{feff}')
        .unwrap_or(text)
        .replace("\r\n", "\n");
    if text.contains('\r') {
        return Err((ImportError::Encoding, "carriage_return"));
    }
    Ok(text)
}

#[cfg(test)]
mod tests;
