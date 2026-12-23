//! Instantánea temporal del TXT: no lee rutas, no escribe archivos ni registra contenido.
mod markers;
mod telegram;

use crate::FrozenLine;
use regex::Regex;
use std::{collections::BTreeMap, sync::LazyLock, time::Instant};
use unicode_normalization::UnicodeNormalization;

pub const INPUT_LIMIT: usize = 10 * 1024 * 1024;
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
            || self.text.len() > 8192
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
                    duration_ms = crate::elapsed_ms(started),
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
                    duration_ms = crate::elapsed_ms(started),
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
        if start == 0 || end < start || end - start >= 256 || end > self.records.len() {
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
mod tests {
    use super::*;
    use crate::{SourceCase, ViewerCase, VisibleLine, verify_initial};
    const ANDROID: &[u8] = include_bytes!("../../../examples/whatsapp/android.txt");
    const IOS: &[u8] = include_bytes!("../../../examples/whatsapp/ios.txt");
    fn parse(text: &str) -> ImportSession {
        ImportSession::parse(text.as_bytes()).unwrap()
    }
    fn lines(n: usize) -> String {
        "21/12/26, 9:15 - Iris: Texto ficticio\n".repeat(n)
    }
    #[test]
    fn imp01_imp02_profiles_and_single_last_message() {
        for bytes in [ANDROID, IOS] {
            let mut session = ImportSession::parse(bytes).unwrap();
            let review = session.review_range(2, 4).unwrap();
            assert_eq!(review.rows()[0].alias, "A");
            assert_eq!(review.rows()[1].text, "Voy a denunciar el vertido.");
            assert_eq!(review.rows()[2].alias, "B");
            assert_eq!(session.review_range(4, 4).unwrap().rows()[0].alias, "A");
            let review = session.review_range(2, 4).unwrap();
            let rows = session.accept(review, true, true, true).unwrap();
            assert_eq!(rows.len(), 3);
        }
        let text = std::str::from_utf8(ANDROID).unwrap().trim_end_matches('\n');
        for text in [
            text.to_owned(),
            format!("\u{feff}{text}\n"),
            text.replace('\n', "\r\n"),
        ] {
            assert_eq!(parse(&text).records.len(), 4);
        }
    }
    #[test]
    fn imp03_imp04_multiline_and_physical_order() {
        let mut session =
            ImportSession::parse(include_bytes!("../../../examples/whatsapp/multilinea.txt"))
                .unwrap();
        let rows = session.review_range(1, 2).unwrap();
        assert_eq!(rows.rows()[0].text, "Parte: uno\n\n  fin ");
        assert!(rows.warnings().contains(&Warning::Continuation));
        let session = parse(
            "21/12/26, 9:15 - Iris: Igual\n21/12/26, 9:15 - Iris: Igual\n21/12/26, 8:00 - Álex: Antes\n",
        );
        assert_eq!(session.records.len(), 3);
        assert!(
            session.records[2]
                .warnings
                .contains(&Warning::ClockBackwards)
        );
    }
    #[test]
    fn imp05_imp06_dates_encoding_and_nul() {
        // Sin un campo mayor que 12 el archivo no demuestra el orden: se pregunta.
        let mut session = parse("3/4/26, 9:15 - Iris: Texto");
        assert_eq!(session.date_order(), None);
        assert_eq!(session.date_question(), Some((3, 4)));
        assert!(matches!(
            session.review_range(1, 1),
            Err(ImportError::DateOrder)
        ));
        session.set_date_order(true).unwrap();
        assert_eq!(session.date_order(), Some(DateOrder::DayMonth));
        assert!(
            session.records[0]
                .warnings
                .contains(&Warning::AmbiguousDate)
        );
        assert!(session.review_range(1, 1).is_ok());
        assert!(matches!(
            ImportSession::parse(b"29/2/25, 9:15 - Iris: Texto"),
            Err(ImportError::Header)
        ));
        for bytes in [b"\xff".as_slice(), b"\0", b"Texto\r"] {
            assert!(matches!(
                ImportSession::parse(bytes),
                Err(ImportError::Encoding)
            ));
        }
        assert_eq!(parse("29/2/2000, 0:00 - Iris: Texto").records.len(), 1);
        assert!(matches!(
            ImportSession::parse(b"29/2/1900, 9:15 - Iris: Texto"),
            Err(ImportError::Header)
        ));
    }
    #[test]
    fn imp07_imp08_input_limits() {
        let mut text = lines(1).into_bytes();
        text.resize(INPUT_LIMIT, b'a');
        assert!(ImportSession::parse(&text).is_ok());
        text.push(b'a');
        assert!(matches!(
            ImportSession::parse(&text),
            Err(ImportError::Size)
        ));
        assert_eq!(parse(&lines(50_000)).records.len(), 50_000);
        assert!(matches!(
            ImportSession::parse(lines(50_001).as_bytes()),
            Err(ImportError::Count)
        ));
    }
    #[test]
    fn imp09_imp10_ranges_and_utf8_bytes() {
        let mut session = parse(&lines(257));
        assert!(session.review_range(1, 1).is_ok());
        assert!(session.review_range(1, 256).is_ok());
        for (start, end) in [(0, 0), (2, 1), (1, 257), (258, 258)] {
            assert!(matches!(
                session.review_range(start, end),
                Err(ImportError::Range)
            ));
        }
        assert!(
            parse(&format!("21/12/26, 9:15 - Iris: {}", "é".repeat(4096)))
                .review_range(1, 1)
                .is_ok()
        );
        assert!(matches!(
            parse(&format!("21/12/26, 9:15 - Iris: {}a", "é".repeat(4096))).review_range(1, 1),
            Err(ImportError::Barrier)
        ));
    }
    #[test]
    fn imp11_imp12_barriers_and_participant_limits() {
        let mut session =
            ImportSession::parse(include_bytes!("../../../examples/whatsapp/barrera.txt")).unwrap();
        assert!(matches!(
            session.review_range(1, 3),
            Err(ImportError::Barrier)
        ));
        assert!(session.review_range(1, 1).is_ok());
        assert!(session.review_range(3, 3).is_ok());
        let text: String = (0..27)
            .map(|n| format!("21/12/26, 9:15 - Persona {n}: Texto\n"))
            .collect();
        let mut session = parse(&text);
        assert_eq!(session.review_range(1, 26).unwrap().rows()[25].alias, "Z");
        assert!(matches!(
            session.review_range(1, 27),
            Err(ImportError::Participants)
        ));
    }
    #[test]
    fn imp13_dubious_headers_fail_closed() {
        assert!(matches!(
            ImportSession::parse(include_bytes!("../../../examples/whatsapp/mezcla.txt")),
            Err(ImportError::Header)
        ));
        for line in [
            "29/2/25, 9:15 - Iris: Texto",
            "21-12-26 9:15 texto",
            "21/12/26, 25:00 - Iris: Texto",
            "[21/12/2026, 09:15:00] Iris: Otro",
        ] {
            assert!(matches!(
                ImportSession::parse(format!("{}{}", lines(1), line).as_bytes()),
                Err(ImportError::Header)
            ));
        }
    }
    #[test]
    fn imp14_imp17_revision_confirmation_and_cancel() {
        let mut session = parse(&lines(3));
        let review = session.review_range(1, 1).unwrap();
        session.mark_barrier(3).unwrap();
        assert!(matches!(
            session.accept(review, true, true, true),
            Err(ImportError::Review)
        ));
        let mut session = parse(&lines(1));
        let review = session.review_range(1, 1).unwrap();
        assert!(matches!(
            session.accept(review, true, false, true),
            Err(ImportError::Review)
        ));
        let mut bytes = lines(3).into_bytes();
        let mut session = ImportSession::parse(&bytes).unwrap();
        bytes.fill(b'X');
        let review = session.review_range(1, 1).unwrap();
        assert_eq!(review.rows()[0].text, "Texto ficticio");
        session.review_range(2, 2).unwrap();
        assert!(matches!(
            session.accept(review, true, true, true),
            Err(ImportError::Review)
        ));
        drop(parse(&lines(1)));
    }

    #[test]
    fn imp_fixed_expected_contract_and_review_warnings() {
        let expected: serde_json::Value =
            serde_json::from_slice(include_bytes!("../../../examples/whatsapp/esperado.json"))
                .unwrap();
        for (name, bytes) in [
            ("android.txt", ANDROID),
            ("ios.txt", IOS),
            (
                "multilinea.txt",
                include_bytes!("../../../examples/whatsapp/multilinea.txt").as_slice(),
            ),
            (
                "barrera.txt",
                include_bytes!("../../../examples/whatsapp/barrera.txt").as_slice(),
            ),
            (
                "mezcla.txt",
                include_bytes!("../../../examples/whatsapp/mezcla.txt").as_slice(),
            ),
        ] {
            let contract = &expected[name];
            let actual = ImportSession::parse(bytes).and_then(|mut session| {
                session.review_range(
                    contract["range"][0].as_u64().unwrap_or(1) as usize,
                    contract["range"][1].as_u64().unwrap_or(1) as usize,
                )
            });
            match actual {
                Err(error) => assert_eq!(error.code(), contract["error"].as_str().unwrap()),
                Ok(review) => {
                    let rows: Vec<_> = review
                        .rows()
                        .iter()
                        .map(|r| serde_json::json!({"alias":r.alias,"text":r.text}))
                        .collect();
                    assert_eq!(serde_json::json!(rows), contract["rows"]);
                }
            }
        }
        let mut session = parse(
            "\u{200e}3/4/26, 9:15 - Álex: Parte: uno\n\u{200e}continuación\n3/4/26, 9:15 - A\u{301}lex: Otro",
        );
        session.set_date_order(true).unwrap();
        let review = session.review_range(1, 2).unwrap();
        assert_eq!(review.rows()[0].alias, "A");
        assert_eq!(review.rows()[1].alias, "B");
        for warning in [
            Warning::Continuation,
            Warning::AmbiguousDate,
            Warning::MultipleDelimiters,
            Warning::Invisible,
            Warning::SimilarLabels,
        ] {
            assert!(review.warnings().contains(&warning));
        }
        assert!(review.rows()[0].text.contains('\u{200e}'));
    }
    #[test]
    fn imp15_imp16_imp18_import_to_two_deliveries() {
        let text = "21/12/26, 9:15 - ETIQUETA_FICTICIA: CUERPO_PRIVADO\n21/12/26, 9:16 - ETIQUETA_FICTICIA: <b>Literal</b> https://invalid.test 555000\n21/12/26, 9:16 - OTRA_ETIQUETA: Público\n";
        let mut session = parse(text);
        let review = session.review_range(1, 3).unwrap();
        let mut source = SourceCase::new(
            session.accept(review, true, true, true).unwrap(),
            "DESTINO_LOCAL".into(),
        )
        .unwrap();
        let initial = source
            .decide(source.preview_initial(&[3]).unwrap(), true, false)
            .unwrap()
            .unwrap();
        let mut viewer = ViewerCase::open(verify_initial(&initial).unwrap()).unwrap();
        let request = viewer.make_request(2).unwrap();
        let grant = source
            .decide(source.preview_request(&request).unwrap(), true, false)
            .unwrap()
            .unwrap();
        viewer.incorporate(&grant).unwrap();
        assert!(matches!(
            viewer.visible_lines()[0],
            VisibleLine::Private { position: 1 }
        ));
        assert!(
            matches!(&viewer.visible_lines()[1],VisibleLine::Revealed {position:2,alias,text} if alias=="A" && text=="<b>Literal</b> https://invalid.test 555000")
        );
    }

    /// Muestra sintética de `examples/` por nombre.
    macro_rules! sample {
        ($dir:literal, $($name:literal),+ $(,)?) => {
            [$(($name, include_bytes!(concat!("../../../examples/", $dir, "/", $name)).as_slice())),+]
        };
    }
    fn numbers(value: &serde_json::Value) -> Vec<usize> {
        value
            .as_array()
            .map(|list| list.iter().map(|n| n.as_u64().unwrap() as usize).collect())
            .unwrap_or_default()
    }
    /// Comprueba una sesión ya leída contra su contrato de `esperado*.json`.
    fn check_contract(name: &str, mut session: ImportSession, contract: &serde_json::Value) {
        assert_eq!(session.profile().token(), contract["profile"], "{name}");
        assert_eq!(session.records().len(), contract["records"], "{name}");
        if let Some(order) = contract.get("date_order") {
            assert_eq!(
                session.date_order().map(DateOrder::token),
                order.as_str(),
                "{name}"
            );
        }
        if let Some(day_first) = contract.get("day_first") {
            let question = &contract["date_question"];
            assert_eq!(
                session.date_question().map(|(a, b)| (a as u64, b as u64)),
                Some((question[0].as_u64().unwrap(), question[1].as_u64().unwrap())),
                "{name}"
            );
            assert!(matches!(
                session.review_range(1, 1),
                Err(ImportError::DateOrder)
            ));
            session
                .set_date_order(day_first.as_bool().unwrap())
                .unwrap();
        }
        let barriers: Vec<_> = session
            .records()
            .iter()
            .enumerate()
            .filter(|(_, r)| r.is_barrier())
            .map(|(i, _)| i + 1)
            .collect();
        assert_eq!(barriers, numbers(&contract["barriers"]), "{name}");
        if contract.get("edited").is_some() {
            let edited: Vec<_> = session
                .records()
                .iter()
                .enumerate()
                .filter(|(_, r)| r.warnings.contains(&Warning::Edited))
                .map(|(i, _)| i + 1)
                .collect();
            assert_eq!(edited, numbers(&contract["edited"]), "{name}");
        }
        let range = numbers(&contract["range"]);
        let review = session.review_range(range[0], range[1]).unwrap();
        let rows: Vec<_> = review
            .rows()
            .iter()
            .map(|r| serde_json::json!({"alias":r.alias,"text":r.text}))
            .collect();
        assert_eq!(serde_json::json!(rows), contract["rows"], "{name}");
        // Cada barrera impide cruzarla.
        for barrier in barriers {
            assert!(matches!(
                session.review_range(barrier, barrier),
                Err(ImportError::Barrier)
            ));
        }
    }

    #[test]
    fn imp19_real_export_formats_by_platform_and_locale() {
        let expected: serde_json::Value = serde_json::from_slice(include_bytes!(
            "../../../examples/whatsapp/esperado-formatos.json"
        ))
        .unwrap();
        let samples = sample!(
            "whatsapp",
            "android-es-12h.txt",
            "android-en-us.txt",
            "android-de.txt",
            "android-pt-br.txt",
            "android-guiones.txt",
            "android-es-marcas.txt",
            "ios-en-us.txt",
            "ios-ca.txt",
            "ios-de.txt",
            "ios-iso.txt",
            "ios-es-marcas.txt",
            "fecha-ambigua.txt",
            "fecha-contradictoria.txt",
            "no-reconocido.txt",
            "hora-12h-invalida.txt",
            "periodo-del-dia.txt",
            "separadores-mezclados.txt",
            "reloj-mezclado.txt",
        );
        assert_eq!(samples.len(), expected.as_object().unwrap().len());
        for (name, bytes) in samples {
            let contract = &expected[name];
            match ImportSession::parse(bytes) {
                Err(error) => assert_eq!(error.code(), contract["error"], "{name}"),
                Ok(session) => check_contract(name, session, contract),
            }
        }
    }
    #[test]
    fn imp20_header_variants_meridiem_spaces_and_direction_marks() {
        // Cada cabecera lleva al mismo mensaje; la hora de la tarde ordena bien.
        for header in [
            "21/12/26, 9:15 - ",
            "21/12/2026, 09:15 - ",
            "21/12/26 9:15 - ",
            "21.12.2026, 09:15 - ",
            "21-12-2026 09:15 - ",
            "2026-12-21, 09:15 - ",
            "2026/12/21, 9:15 - ",
            "12/21/26, 9:15 AM - ",
            "12/21/26, 9:15\u{202f}AM - ",
            "12/21/26, 9:15\u{a0}am - ",
            "21/12/26, 9:15 a. m. - ",
            "21/12/26, 9:15\u{202f}a.\u{202f}m. - ",
            "21/12/26, 9:15 a.\u{a0}m. - ",
            "21/12/26, 9:15 a.m. - ",
            "\u{200e}21/12/26, 9:15 - ",
            "[21/12/26, 9:15:00] ",
            "[21/12/26 9:15:00] ",
            "\u{200e}[21/12/26, 9:15:00\u{202f}AM] ",
            "\u{200f}[21.12.26, 09:15:00] ",
            "[2026-12-21, 09:15:00] ",
        ] {
            let mut session = parse(&format!("{header}\u{200e}Iris\u{200e}: Texto ficticio"));
            assert!(session.date_order().is_some(), "{header}");
            let record = &session.records()[0];
            assert_eq!(record.label.as_deref(), Some("Iris"), "{header}");
            assert_eq!(record.text, "Texto ficticio", "{header}");
            assert_eq!(record.header, header);
            assert!(record.warnings.contains(&Warning::Invisible));
            assert_eq!(session.review_range(1, 1).unwrap().rows()[0].alias, "A");
        }
        // 12 a. m. es medianoche y 12 p. m. mediodía: no hay retroceso.
        let session = parse(
            "12/21/26, 12:05 AM - Iris: Uno\n12/21/26, 11:59 AM - Iris: Dos\n12/21/26, 12:01 PM - Iris: Tres\n12/21/26, 1:00 PM - Iris: Cuatro\n12/21/26, 9:00 AM - Iris: Cinco",
        );
        let backwards: Vec<_> = session
            .records()
            .iter()
            .map(|r| r.warnings.contains(&Warning::ClockBackwards))
            .collect();
        assert_eq!(backwards, [false, false, false, false, true]);
        assert_eq!(session.date_order(), Some(DateOrder::MonthDay));
        // Formas no admitidas: se rechazan, nunca se adjuntan al mensaje previo.
        for line in [
            "21/12/26, 0:15 AM - Iris: Texto",
            "21/12/26, 13:15 p. m. - Iris: Texto",
            "21/12/26, 9:60 - Iris: Texto",
            "21/12/026, 9:15 - Iris: Texto",
            "121/12/26, 9:15 - Iris: Texto",
            "21.12/26, 9:15 - Iris: Texto",
            "21.12.26, 9:15 nachm. - Iris: Texto",
            "21/12/26, 9:15 PM - Iris: Texto",
            "21.12.26, 9:15 - Iris: Texto",
            "2026-12-21, 9:15 - Iris: Texto",
            "[21/12/26, 9:15:00] Iris: Texto",
            "31/4/26, 9:15 - Iris: Texto",
            "12/21/26, 9:15 - Iris: Texto",
        ] {
            assert!(
                matches!(
                    ImportSession::parse(format!("{}{}", lines(1), line).as_bytes()),
                    Err(ImportError::Header)
                ),
                "{line}"
            );
        }
        // Sin el otro archivo delante, año primero valida mes y día.
        assert!(matches!(
            ImportSession::parse(b"2026-13-01, 9:15 - Iris: Texto"),
            Err(ImportError::Header)
        ));
        assert!(matches!(
            ImportSession::parse(b"2/30/26, 9:15 - Iris: Texto"),
            Err(ImportError::Header)
        ));
    }
    #[test]
    fn imp21_date_order_is_proven_by_the_file_or_asked() {
        // Un campo mayor que 12 en cualquier cabecera decide todo el archivo.
        let session = parse("3/4/26, 9:15 - Iris: Uno\n25/4/26, 9:15 - Iris: Dos");
        assert_eq!(session.date_order(), Some(DateOrder::DayMonth));
        assert!(!session.date_order_by_person());
        assert_eq!(session.date_question(), None);
        assert!(session.records().iter().all(|r| r.warnings.is_empty()));
        let mut session = parse("3/4/26, 9:15 - Iris: Uno\n3/25/26, 9:15 - Iris: Dos");
        assert_eq!(session.date_order(), Some(DateOrder::MonthDay));
        // Lo que demuestra el archivo no se puede cambiar a mano.
        let revision = session.revision;
        assert!(matches!(
            session.set_date_order(true),
            Err(ImportError::DateOrder)
        ));
        assert_eq!(session.revision, revision);
        assert_eq!(session.date_order(), Some(DateOrder::MonthDay));
        // Si día y mes coinciden siempre, el orden no cambia nada: no se pregunta.
        let mut session = parse("5/5/26, 9:15 - Iris: Uno\n6/6/26, 9:15 - Iris: Dos");
        assert_eq!(session.date_order(), Some(DateOrder::DayMonth));
        assert!(session.review_range(1, 2).unwrap().warnings().is_empty());
        // Sin prueba: se pregunta, y la respuesta cambia la lectura.
        let text = "1/2/26, 9:15 - Iris: Uno\n2/1/26, 9:15 - Iris: Dos";
        let mut session = parse(text);
        assert_eq!(session.date_order(), None);
        assert_eq!(session.date_question(), Some((1, 2)));
        assert!(session.records().iter().all(|r| r.warnings.is_empty()));
        session.set_date_order(true).unwrap();
        // 1 de febrero y después 2 de enero: retrocede.
        assert!(
            session.records()[1]
                .warnings
                .contains(&Warning::ClockBackwards)
        );
        let stale = session.review_range(1, 2).unwrap();
        assert!(stale.warnings().contains(&Warning::AmbiguousDate));
        // Cambiar la respuesta invalida la revisión anterior.
        session.set_date_order(false).unwrap();
        assert_eq!(session.date_order(), Some(DateOrder::MonthDay));
        assert!(session.date_order_by_person());
        assert!(
            !session.records()[1]
                .warnings
                .contains(&Warning::ClockBackwards)
        );
        assert!(matches!(
            session.accept(stale, true, true, true),
            Err(ImportError::Review)
        ));
    }
    #[test]
    fn imp22_markers_by_language_deleted_edited_and_ios_notices() {
        for body in [
            "<Multimedia omitido>",
            "<Media omitted>",
            "<Fitxers multimèdia omesos>",
            "<Medien ausgeschlossen>",
            "<Médias omis>",
            "<Media omessi>",
            "<Mídia oculta>",
            "<Ficheiro não revelado>",
            "\u{200e}imagen omitida",
            "\u{200e}Video omitido",
            "\u{200e}GIF omitido",
            "\u{200e}image omitted",
            "\u{200e}Imatge omesa",
            "\u{200e}Bild weggelassen",
            "\u{200e}image absente",
            "\u{200e}immagine omessa",
            "\u{200e}imagem ocultada",
            "\u{200e}<adjunto: 00000001-PHOTO-2026-12-21-09-15-00.jpg>",
            "\u{200e}<attached: 00000001-PHOTO-2026-12-21-09-15-00.jpg>",
            "\u{200e}<adjunt: 00000001-PHOTO-2026-12-21-09-15-00.jpg>",
            "IMG-20261221-WA0001.jpg (archivo adjunto)",
            "IMG-20261221-WA0001.jpg (file attached)",
            "\u{200e}IMG-20261221-WA0001.jpg (Datei angehängt)",
            "Se eliminó este mensaje.",
            "Eliminaste este mensaje.",
            "This message was deleted",
            "You deleted this message.",
            "Aquest missatge s'ha eliminat",
            "Diese Nachricht wurde gelöscht.",
            "ubicación: https://maps.google.com/?q=0.0,0.0",
            "<Se omitió el mensaje de voz de reproducción única.>",
            "  ",
        ] {
            let mut session = parse(&format!("21/12/26, 9:15 - Iris: {body}"));
            assert!(session.records()[0].is_barrier(), "{body}");
            assert!(matches!(
                session.review_range(1, 1),
                Err(ImportError::Barrier)
            ));
        }
        // Texto corriente que se parece a un marcador: no es barrera.
        for body in [
            "La imagen omitida era la del cartel.",
            "ubicación: te la paso luego",
            "Dijo que se eliminó este mensaje. Y otro.",
            "<Multimedia omitido> y algo más",
        ] {
            assert!(
                !parse(&format!("21/12/26, 9:15 - Iris: {body}")).records()[0].is_barrier(),
                "{body}"
            );
        }
        // Editado: el cuerpo se conserva literal, con su marca, y se avisa.
        for body in [
            "Texto ficticio <Se editó este mensaje.>",
            "Texto ficticio \u{200e}<Se editó este mensaje.>",
            "Texto ficticio <This message was edited>",
            "Texto ficticio <Aquest missatge s'ha editat>",
            "Uno\ndos <Se editó este mensaje.>",
        ] {
            let mut session = parse(&format!("[21/12/26, 9:15:00] Iris: {body}"));
            let review = session.review_range(1, 1).unwrap();
            assert_eq!(review.rows()[0].text, body);
            assert!(review.warnings().contains(&Warning::Edited), "{body}");
        }
        assert!(
            !parse("21/12/26, 9:15 - Iris: Se editó este mensaje ayer").records()[0]
                .warnings
                .contains(&Warning::Edited)
        );
        // En iOS un cuerpo que empieza por U+200E lo escribió la aplicación.
        let ios = parse("[21/12/26, 9:15:00] Grupo ficticio: \u{200e}Iris creó el grupo.");
        assert!(ios.records()[0].is_barrier());
        // En Android esa marca solo produce un aviso; el evento va sin autor.
        let android = parse(
            "21/12/26, 9:15 - Iris: \u{200e}Texto\n21/12/26, 9:16 - Iris creó el grupo \"Ficticio\"",
        );
        assert!(!android.records()[0].is_barrier());
        assert!(android.records()[0].warnings.contains(&Warning::Invisible));
        assert!(android.records()[1].is_barrier());
        // Las marcas de dirección alrededor de un teléfono no crean otro alias.
        let mut session = parse(
            "21/12/26, 9:15 - \u{202a}+34 600 000 000\u{202c}: Uno\n21/12/26, 9:16 - +34 600 000 000: Dos",
        );
        let review = session.review_range(1, 2).unwrap();
        assert_eq!(review.rows()[1].alias, "A");
    }
    #[test]
    fn imp23_telegram_single_chat_json() {
        let expected: serde_json::Value =
            serde_json::from_slice(include_bytes!("../../../examples/telegram/esperado.json"))
                .unwrap();
        for (name, bytes) in sample!(
            "telegram",
            "result.json",
            "cuenta-completa.json",
            "no-es-chat.json"
        ) {
            let contract = &expected[name];
            match ImportSession::parse_telegram(bytes) {
                Err(error) => assert_eq!(error.code(), contract["error"], "{name}"),
                Ok(session) => check_contract(name, session, contract),
            }
        }
        let mut session =
            ImportSession::parse_telegram(include_bytes!("../../../examples/telegram/result.json"))
                .unwrap();
        assert_eq!(session.date_order(), Some(DateOrder::YearFirst));
        assert_eq!(session.date_question(), None);
        assert!(session.set_date_order(true).is_err());
        // Texto con formato: se concatena literal, sin etiquetas ni enlaces activos.
        let review = session.review_range(6, 7).unwrap();
        assert_eq!(
            review.rows()[0].text,
            "Mira https://invalid.test/aviso y dime hoy.\nSegunda línea."
        );
        assert_eq!(review.rows()[0].alias, "A");
        assert_eq!(review.rows()[1].alias, "B");
        assert!(review.warnings().contains(&Warning::Edited));
        assert!(review.warnings().contains(&Warning::Forwarded));
        assert_eq!(session.records()[5].header, "2026-12-21T09:18:00");
        // La foto con pie conserva su texto en la revisión, pero es barrera.
        assert_eq!(session.records()[4].text, "Foto ficticia del cartel.");
        assert!(matches!(
            session.review_range(4, 5),
            Err(ImportError::Barrier)
        ));
    }
    fn telegram(messages: &str) -> Result<ImportSession, ImportError> {
        ImportSession::parse_telegram(
            format!(
                r#"{{"name":"Ficticio","type":"personal_chat","id":1,"messages":[{messages}]}}"#
            )
            .as_bytes(),
        )
    }
    fn message(extra: &str) -> String {
        format!(
            r#"{{"id":1,"type":"message","date":"2026-12-21T09:15:00","from":"Iris","from_id":"user1","text":"Texto ficticio"{extra}}}"#
        )
    }
    #[test]
    fn imp24_telegram_strict_limits_and_negative_cases() {
        assert_eq!(telegram(&message("")).unwrap().records().len(), 1);
        // Homónimos con identificador distinto no comparten alias.
        let other = message("").replace("user1", "user2");
        let mut session = telegram(&format!("{},{other}", message(""))).unwrap();
        let review = session.review_range(1, 2).unwrap();
        assert_eq!(review.rows()[1].alias, "B");
        assert!(review.warnings().contains(&Warning::SimilarLabels));
        // Identificador numérico de exportaciones antiguas y retroceso de hora.
        let old = message("")
            .replace(r#""user1""#, "1")
            .replace("09:15:00", "09:10:00");
        let session = telegram(&format!("{},{old}", message(""))).unwrap();
        assert!(
            session.records()[1]
                .warnings
                .contains(&Warning::ClockBackwards)
        );
        // Contenido que no es solo texto: barrera, nunca texto inventado.
        for extra in [
            r#","photo":"(File not included. Change data exporting settings to download.)""#,
            r#","file":"f","media_type":"voice_message""#,
            r#","poll":{"question":"q","closed":false,"total_voters":0,"answers":[]}"#,
            r#","location_information":{"latitude":0.0,"longitude":0.0}"#,
            r#","contact_information":{"first_name":"x","last_name":"","phone_number":""}"#,
            r#","clave_desconocida":1"#,
        ] {
            assert!(
                telegram(&message(extra)).unwrap().records()[0].is_barrier(),
                "{extra}"
            );
        }
        for kind in ["service", "unsupported"] {
            let service =
                message("").replace(r#""type":"message""#, &format!(r#""type":"{kind}""#));
            assert!(telegram(&service).unwrap().records()[0].is_barrier());
        }
        let anonymous = message("").replace(r#""from":"Iris""#, r#""from":null"#);
        assert!(telegram(&anonymous).unwrap().records()[0].is_barrier());
        let empty = message("").replace("Texto ficticio", "");
        assert!(telegram(&empty).unwrap().records()[0].is_barrier());
        // Claves compatibles con un mensaje de texto.
        let plain = message(
            r#","reply_to_message_id":1,"reactions":[{"type":"emoji","count":1,"emoji":"x","recent":[{"from":"Iris","from_id":"user1","date":"2026-12-21T09:15:00"}]}],"text_entities":[{"type":"plain","text":"Texto ficticio"}]"#,
        );
        assert!(!telegram(&plain).unwrap().records()[0].is_barrier());
        // JSON inválido, repetido, truncado o con otra forma.
        for bytes in [
            "".to_owned(),
            "[]".to_owned(),
            "{}".to_owned(),
            r#"{"messages":{}}"#.to_owned(),
            r#"{"messages":[]}"#.to_owned(),
            r#"{"messages":[1]}"#.to_owned(),
            r#"{"messages":[{"type":"message","text":5}]}"#.to_owned(),
            r#"{"messages":[{"type":"message","text":[{"type":"bold"}]}]}"#.to_owned(),
            r#"{"messages":[{"type":"message","type":"service"}]}"#.to_owned(),
            r#"{"messages":[],"messages":[]}"#.to_owned(),
            r#"{"messages":[{"type":"message","text":"a"}]"#.to_owned(),
            r#"{"messages":[{"type":"message","text":"a"}]} sobra"#.to_owned(),
            "21/12/26, 9:15 - Iris: Texto".to_owned(),
        ] {
            assert!(
                matches!(
                    ImportSession::parse_telegram(bytes.as_bytes()),
                    Err(ImportError::Json)
                ),
                "{bytes}"
            );
        }
        // Profundidad: se rechaza antes de analizar, aunque esté en una clave ignorada.
        let nested = |depth: usize| {
            message(&format!(
                r#","reactions":{}{}"#,
                "[".repeat(depth),
                "]".repeat(depth)
            ))
        };
        // Raíz, lista de mensajes y mensaje ya suman tres niveles.
        assert!(telegram(&nested(telegram::MAX_DEPTH - 3)).is_ok());
        assert!(matches!(
            telegram(&nested(telegram::MAX_DEPTH - 2)),
            Err(ImportError::Json)
        ));
        // Los corchetes dentro de una cadena no cuentan como anidamiento.
        let quoted = message("").replace("Texto ficticio", &"[{".repeat(64));
        assert_eq!(
            telegram(&quoted).unwrap().records()[0].text,
            "[{".repeat(64)
        );
        // Codificación, caracteres de control y tamaño.
        assert!(matches!(
            ImportSession::parse_telegram(b"\xff"),
            Err(ImportError::Encoding)
        ));
        for escape in ["\\u0000", "\\r"] {
            let control = message("").replace("Texto ficticio", &format!("a{escape}b"));
            assert!(matches!(telegram(&control), Err(ImportError::Encoding)));
        }
        let crlf = message("").replace("Texto ficticio", "a\\r\\nb");
        assert_eq!(telegram(&crlf).unwrap().records()[0].text, "a\nb");
        let mut large = format!("\u{feff}{{\"messages\":[{}]}}", message("")).into_bytes();
        large.resize(INPUT_LIMIT, b' ');
        assert!(ImportSession::parse_telegram(&large).is_ok());
        large.push(b' ');
        assert!(matches!(
            ImportSession::parse_telegram(&large),
            Err(ImportError::Size)
        ));
        // Recuento: 50 000 mensajes cargan y uno más se rechaza entero.
        let short = r#"{"type":"message","from":"I","text":"t"}"#;
        let many = |n: usize| vec![short; n].join(",");
        assert_eq!(telegram(&many(50_000)).unwrap().records().len(), 50_000);
        assert!(matches!(telegram(&many(50_001)), Err(ImportError::Count)));
    }
    #[test]
    fn imp25_stable_codes_and_plain_messages() {
        let all = [
            (ImportError::Input, "IMP_INPUT"),
            (ImportError::Size, "IMP_SIZE"),
            (ImportError::Encoding, "IMP_ENCODING"),
            (ImportError::Header, "IMP_HEADER"),
            (ImportError::Count, "IMP_COUNT"),
            (ImportError::Range, "IMP_RANGE"),
            (ImportError::Barrier, "IMP_BARRIER"),
            (ImportError::Participants, "IMP_PARTICIPANTS"),
            (ImportError::Review, "IMP_REVIEW"),
            (ImportError::DateOrder, "IMP_DATE_ORDER"),
            (ImportError::Json, "IMP_JSON"),
        ];
        for (error, code) in all {
            assert_eq!(error.code(), code);
            // La frase para la persona nunca es el código interno.
            assert_eq!(error.to_string(), error.message());
            assert!(!error.message().contains("IMP_") && error.message().len() > 20);
        }
    }

    use sealedlines_diagnostics::testing::{capture, capture_lines, named};
    use sealedlines_diagnostics::{Config, Format};

    #[test]
    fn log_import_parsed_carries_only_counts() {
        for (bytes, profile) in [(ANDROID, "android"), (IOS, "ios")] {
            let (session, events) = capture(|| ImportSession::parse(bytes).unwrap());
            assert_eq!(events.len(), 1);
            let event = named(&events, "import.parsed")[0];
            assert_eq!(event["level"], "INFO");
            assert_eq!(event["component"], "transcript");
            assert_eq!(event["profile"], profile);
            assert_eq!(event["entries"], session.records.len());
            assert_eq!(event["bytes"], bytes.len());
            assert!(event["warnings"].is_u64() && event["duration_ms"].is_u64());
        }
    }
    #[test]
    fn log_new_sources_date_order_and_json_rejections_carry_no_content() {
        const SENTINELS: [&str; 3] = ["ALIAS_CENTINELA", "CUERPO_CENTINELA", "user987654321"];
        let json = r#"{"name":"ALIAS_CENTINELA","type":"personal_chat","id":1,"messages":[{"id":1,"type":"message","date":"2026-12-21T09:15:00","from":"ALIAS_CENTINELA","from_id":"user987654321","text":"CUERPO_CENTINELA"}]}"#;
        let ((), events) = capture(|| {
            ImportSession::parse_telegram(json.as_bytes()).unwrap();
            let mut session = parse("3/4/26, 9:15 - ALIAS_CENTINELA: CUERPO_CENTINELA");
            assert!(session.review_range(1, 1).is_err());
            session.set_date_order(true).unwrap();
            let mut proven = parse("21/12/26, 9:15 - ALIAS_CENTINELA: CUERPO_CENTINELA");
            assert!(proven.set_date_order(false).is_err());
            for (bytes, reason) in [
                (json.replace("\"messages\"", "\"chats\""), "account_export"),
                (json.replace("\"messages\"", "\"otros\""), "not_chat"),
                (
                    json.replace("\"text\":", "\"text\":[[[[[[[[[[[[]]]]]]]]]]]],\"x\":"),
                    "depth",
                ),
                (json[..json.len() - 1].to_owned(), "json"),
            ] {
                assert!(
                    ImportSession::parse_telegram(bytes.as_bytes()).is_err(),
                    "{reason}"
                );
            }
            assert!(
                ImportSession::parse(
                    b"13/1/26, 9:15 - ALIAS_CENTINELA: CUERPO_CENTINELA\n1/13/26, 9:15 - ALIAS_CENTINELA: CUERPO_CENTINELA"
                )
                .is_err()
            );
        });
        let parsed = named(&events, "import.parsed");
        assert_eq!(parsed[0]["profile"], "telegram");
        assert_eq!(parsed[0]["pending"], false);
        assert_eq!(parsed[1]["profile"], "android");
        assert_eq!(parsed[1]["pending"], true);
        let rejected = named(&events, "import.range_rejected");
        assert_eq!(rejected[0]["error_code"], "IMP_DATE_ORDER");
        let set = named(&events, "import.date_order_set");
        assert_eq!(set.len(), 1);
        assert_eq!(set[0]["level"], "INFO");
        let refused = named(&events, "import.date_order_rejected");
        assert_eq!(refused.len(), 1);
        assert_eq!(refused[0]["level"], "WARN");
        assert_eq!(refused[0]["error_code"], "IMP_DATE_ORDER");
        let reasons: Vec<_> = named(&events, "import.rejected")
            .iter()
            .map(|e| (e["error_code"].clone(), e["reason"].clone()))
            .collect();
        assert_eq!(
            serde_json::json!(reasons),
            serde_json::json!([
                ["IMP_JSON", "account_export"],
                ["IMP_JSON", "not_chat"],
                ["IMP_JSON", "depth"],
                ["IMP_JSON", "json"],
                ["IMP_HEADER", "date_order"]
            ])
        );
        let all = serde_json::to_string(&events).unwrap();
        for sentinel in SENTINELS {
            assert!(!all.contains(sentinel), "{sentinel}");
        }
        assert!(!all.contains("[redacted]"));
    }
    #[test]
    fn log_import_rejected_names_the_failing_check() {
        let mut oversized = lines(1).into_bytes();
        oversized.resize(INPUT_LIMIT + 1, b'a');
        let many = lines(50_001);
        for (bytes, code, reason) in [
            (oversized.as_slice(), "IMP_SIZE", "size"),
            (b"\xff".as_slice(), "IMP_ENCODING", "encoding"),
            (b"\0", "IMP_ENCODING", "nul"),
            (b"Texto\r", "IMP_ENCODING", "carriage_return"),
            (
                include_bytes!("../../../examples/whatsapp/mezcla.txt").as_slice(),
                "IMP_HEADER",
                "mixed_profiles",
            ),
            (many.as_bytes(), "IMP_COUNT", "count"),
            (b"29/2/25, 9:15 - Iris: Texto", "IMP_HEADER", "date"),
            (
                b"21/12/26, 9:15 - Iris: Texto\n21-12-26 9:15 texto",
                "IMP_HEADER",
                "header",
            ),
            (b"Texto sin cabecera", "IMP_HEADER", "orphan_line"),
            (b"", "IMP_HEADER", "empty"),
        ] {
            let (result, events) = capture(|| ImportSession::parse(bytes).map(|_| ()));
            assert_eq!(result.unwrap_err().code(), code);
            assert_eq!(events.len(), 1, "{reason}");
            let event = named(&events, "import.rejected")[0];
            assert_eq!(event["level"], "WARN");
            assert_eq!(event["error_code"], code);
            assert_eq!(event["reason"], reason);
            assert_eq!(event["bytes"], bytes.len());
        }
    }
    #[test]
    fn log_review_accept_and_barrier_events() {
        let text: String = (0..27)
            .map(|n| format!("21/12/26, 9:15 - Persona {n}: Texto\n"))
            .collect();
        let ((), events) = capture(|| {
            let mut session = parse(&text);
            session.review_range(2, 4).unwrap();
            assert!(session.review_range(0, 0).is_err());
            assert!(session.review_range(1, 27).is_err());
            assert!(session.mark_barrier(0).is_err());
            session.mark_barrier(27).unwrap();
            let stale = session.review_range(1, 2).unwrap();
            session.mark_barrier(26).unwrap();
            assert!(session.accept(stale, true, true, true).is_err());
            let mut session = parse(&text);
            let review = session.review_range(1, 2).unwrap();
            assert!(session.accept(review, true, false, true).is_err());
            let mut session = parse(&text);
            let review = session.review_range(1, 5).unwrap();
            session.accept(review, true, true, true).unwrap();
        });
        let reviewed = named(&events, "import.range_reviewed");
        assert_eq!(reviewed[0]["level"], "DEBUG");
        assert_eq!(reviewed[0]["rows"], 3);
        assert_eq!(reviewed[0]["participants"], 3);
        assert_eq!(reviewed[0]["warnings"], 0);
        let codes: Vec<_> = named(&events, "import.range_rejected")
            .iter()
            .map(|e| (e["level"].clone(), e["error_code"].clone()))
            .collect();
        assert_eq!(
            serde_json::json!(codes),
            serde_json::json!([["WARN", "IMP_RANGE"], ["WARN", "IMP_PARTICIPANTS"]])
        );
        assert_eq!(
            named(&events, "import.barrier_rejected")[0]["error_code"],
            "IMP_RANGE"
        );
        assert_eq!(named(&events, "import.barrier_marked").len(), 2);
        let reasons: Vec<_> = named(&events, "import.accept_rejected")
            .iter()
            .map(|e| {
                assert_eq!(e["level"], "WARN");
                assert_eq!(e["error_code"], "IMP_REVIEW");
                e["reason"].clone()
            })
            .collect();
        assert_eq!(reasons, ["stale_review", "missing_confirmation"]);
        let accepted = named(&events, "import.accepted");
        assert_eq!(accepted.len(), 1);
        assert_eq!(accepted[0]["level"], "INFO");
        assert_eq!(accepted[0]["rows"], 5);
    }

    /// Segmentos base64url de todo lo firmado dentro de un archivo de intercambio.
    fn segments(file: &[u8], into: &mut Vec<String>) {
        let envelope: serde_json::Value = serde_json::from_slice(file).unwrap();
        for field in ["receiptId", "requestId"] {
            if let Some(id) = envelope.get(field).and_then(|v| v.as_str()) {
                into.push(id.into());
            }
        }
        if let Some(key) = envelope.get("key") {
            into.push(key["x"].as_str().unwrap().into());
            into.push(key["y"].as_str().unwrap().into());
        }
        let Some(delivery) = envelope.get("delivery").and_then(|v| v.as_str()) else {
            return;
        };
        into.extend(delivery.split('.').map(str::to_owned));
        let (_, payload) = crate::read_compact(delivery).unwrap();
        let payload: serde_json::Value = serde_json::from_slice(&payload).unwrap();
        into.push(payload["receiptId"].as_str().unwrap().into());
        if let Some(id) = payload.get("requestId").and_then(|v| v.as_str()) {
            into.push(id.into());
        }
        into.extend(
            payload["presentation"]
                .as_str()
                .unwrap()
                .split(['~', '.'])
                .filter(|part| !part.is_empty())
                .map(str::to_owned),
        );
    }

    #[test]
    fn log_full_flow_leaks_no_content_identifiers_or_signed_material() {
        const SENTINELS: [&str; 6] = [
            "ETIQUETA_CENTINELA",
            "OTRA_CENTINELA",
            "CUERPO_CENTINELA_UNO",
            "CUERPO_CENTINELA_DOS",
            "CUERPO_CENTINELA_TRES",
            "DESTINO_CENTINELA",
        ];
        let text = "21/12/26, 9:15 - ETIQUETA_CENTINELA: CUERPO_CENTINELA_UNO\n21/12/26, 9:16 - ETIQUETA_CENTINELA: CUERPO_CENTINELA_DOS\ncontinúa CUERPO_CENTINELA_DOS\n21/12/26, 9:17 - OTRA_CENTINELA: CUERPO_CENTINELA_TRES\n";
        let (secrets, events) = capture(|| {
            let mut secrets = Vec::new();
            // Rechazos con el mismo contenido: tampoco pueden citarlo.
            assert!(
                ImportSession::parse(
                    format!("{text}21-12-26 9:15 CUERPO_CENTINELA_UNO").as_bytes()
                )
                .is_err()
            );
            let mut session = parse(text);
            assert!(session.review_range(1, 9).is_err());
            let review = session.review_range(1, 3).unwrap();
            let mut source = SourceCase::new(
                session.accept(review, true, true, true).unwrap(),
                "DESTINO_CENTINELA".into(),
            )
            .unwrap();
            secrets.push(source.receipt_id().to_owned());
            let initial = source
                .decide(source.preview_initial(&[3]).unwrap(), true, false)
                .unwrap()
                .unwrap();
            let mut viewer = ViewerCase::open(verify_initial(&initial).unwrap()).unwrap();
            secrets.push(viewer.receipt_id().to_owned());
            assert!(viewer.compare_receipt("REFERENCIA_CENTINELA").is_err());
            secrets.push("REFERENCIA_CENTINELA".into());
            viewer.compare_receipt(source.receipt_id()).unwrap();
            let request = viewer.make_request(2).unwrap();
            viewer.make_request(2).unwrap();
            let denied = viewer.make_request(1).unwrap();
            assert!(
                source
                    .decide(source.preview_request(&denied).unwrap(), false, false)
                    .unwrap()
                    .is_none()
            );
            let grant = source
                .decide(source.preview_request(&request).unwrap(), true, false)
                .unwrap()
                .unwrap();
            assert!(source.preview_request(&request).is_err());
            // Una entrega manipulada pasa por los rechazos de verificación.
            let mut tampered = grant.clone();
            let at = tampered.len() - 12;
            tampered[at] = if tampered[at] == b'A' { b'B' } else { b'A' };
            assert!(viewer.incorporate(&tampered).is_err());
            viewer.incorporate(&grant).unwrap();
            viewer.incorporate(&grant).unwrap();
            assert!(viewer.incorporate(&request).is_err());
            // Guardar y restaurar repite toda la verificación.
            let stored = source.snapshot().unwrap();
            SourceCase::restore(&stored).unwrap();
            ViewerCase::restore(&viewer.snapshot().unwrap()).unwrap();
            let mut damaged = stored.to_vec();
            let at = damaged.len() / 2;
            damaged[at] ^= 1;
            let _ = SourceCase::restore(&damaged);
            for file in [&initial, &request, &denied, &grant] {
                segments(file, &mut secrets);
            }
            secrets
        });
        let all = serde_json::to_string(&events).unwrap();
        for sentinel in SENTINELS {
            assert!(!all.contains(sentinel), "{sentinel}");
        }
        assert!(secrets.len() > 20);
        for secret in &secrets {
            assert!(secret.len() >= 16, "segmento demasiado corto para buscarlo");
            assert!(
                !all.contains(secret.as_str()),
                "material firmado o identificador en el registro"
            );
        }
        assert!(!all.contains("[redacted]"));
        assert!(!all.contains("urn:uuid"));
        for event in &events {
            assert!(event["event_name"].is_string(), "{event}");
            assert!(event["message"].is_string(), "{event}");
        }
        for name in [
            "import.parsed",
            "import.rejected",
            "import.accepted",
            "issuance.created",
            "delivery.signed",
            "signature.verified",
            "signature.rejected",
            "request.prepared",
            "request.rejected",
            "delivery.incorporated",
            "delivery.rejected",
            "case.restored",
            "case.snapshot",
            "document.read",
        ] {
            assert!(!named(&events, name).is_empty(), "{name}");
        }
        // Con el nivel INFO el mismo recorrido deja solo las transiciones.
        let config = Config {
            level: tracing::level_filters::LevelFilter::INFO,
            format: Format::Json,
            burst: u32::MAX,
            ..Config::default()
        };
        let ((), lines) = capture_lines(&config, || {
            let mut session = parse(text);
            let review = session.review_range(1, 3).unwrap();
            let mut source = SourceCase::new(
                session.accept(review, true, true, true).unwrap(),
                "DESTINO_CENTINELA".into(),
            )
            .unwrap();
            let initial = source
                .decide(source.preview_initial(&[3]).unwrap(), true, false)
                .unwrap()
                .unwrap();
            let mut viewer = ViewerCase::open(verify_initial(&initial).unwrap()).unwrap();
            let request = viewer.make_request(2).unwrap();
            let grant = source
                .decide(source.preview_request(&request).unwrap(), true, false)
                .unwrap()
                .unwrap();
            viewer.incorporate(&grant).unwrap();
        });
        let names: Vec<_> = lines
            .lines()
            .map(|l| serde_json::from_str::<serde_json::Value>(l).unwrap()["event_name"].clone())
            .collect();
        assert_eq!(
            names,
            [
                "import.parsed",
                "import.accepted",
                "issuance.created",
                "delivery.incorporated"
            ]
        );
    }
}
