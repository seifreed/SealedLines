//! TXT de «Exportar chat» de WhatsApp: gramática de las cabeceras, lectura
//! línea a línea y orden de los campos de fecha.
use super::{
    DateOrder, Profile, Record, Rejection, Warning, decode, direction_mark, invisible, markers,
};
use crate::limits::RECORD_LIMIT;
use regex::{Captures, Regex};
use std::sync::LazyLock;

/// Fecha y hora de una cabecera. Grupos: campo 1, separador, campo 2,
/// separador, campo 3, coma, hora, minutos, segundos e indicador a. m./p. m.
const DATE_TIME: &str = r"([0-9]{1,4})([/.\-])([0-9]{1,2})([/.\-])([0-9]{1,4})(,)?[ \x{a0}\x{202f}]([0-9]{1,2}):([0-9]{2})(?::([0-9]{2}))?(?:[ \x{a0}\x{202f}]?([aApP])(?:\.[ \x{a0}\x{202f}]?[mM]\.|[mM]))?";
/// Grupos de captura de una cabecera, en el orden de `DATE_TIME`.
const FIRST_FIELD: usize = 1;
const FIRST_SEPARATOR: usize = 2;
const SECOND_FIELD: usize = 3;
const SECOND_SEPARATOR: usize = 4;
const THIRD_FIELD: usize = 5;
const COMMA: usize = 6;
const HOUR: usize = 7;
const MINUTE: usize = 8;
const SECONDS: usize = 9;
const MERIDIEM: usize = 10;
/// Lo que sigue a la fecha: etiqueta y cuerpo, o un evento sin autor.
const REST: usize = 11;

/// Cifras de un año completo y de uno abreviado.
const LONG_YEAR: usize = 4;
const SHORT_YEAR: usize = 2;
/// Cifras máximas de un día o de un mes.
const DAY_OR_MONTH: usize = 2;
/// Siglo que se supone a un año de dos cifras.
const CENTURY: u16 = 2000;
const MONTHS: u16 = 12;
/// Horas de cada mitad del día en un reloj de doce horas.
const HALF_DAY: u16 = 12;
const LAST_HOUR: u16 = 23;
const LAST_MINUTE: u16 = 59;
const LAST_SECOND: u16 = 59;
/// Separador entre la etiqueta de quien escribe y el cuerpo.
const LABEL_DELIMITER: &str = ": ";

/// Gramáticas de cabecera, compiladas una vez.
struct Grammar {
    android: Regex,
    ios: Regex,
    /// Línea que parece una cabecera sin serlo: se rechaza en vez de adjuntarse.
    suspicious: Regex,
}
impl Grammar {
    fn compile() -> Result<Self, regex::Error> {
        Ok(Self {
            android: Regex::new(&format!(
                r"^[\x{{200e}}\x{{200f}}]{{0,2}}{DATE_TIME} - (.*)$"
            ))?,
            ios: Regex::new(&format!(
                r"^[\x{{200e}}\x{{200f}}]{{0,2}}\[{DATE_TIME}\] (.*)$"
            ))?,
            suspicious: Regex::new(
                r"^[\x{200e}\x{200f}]{0,2}\[?[0-9]{1,4}[/.-][0-9]{1,4}[/.-][0-9]{1,4}[, \x{a0}\x{202f}][ ]*[0-9]{1,4}:",
            )?,
        })
    }
}
/// Único punto donde una expresión integrada podría no compilar: las tres son
/// constantes del programa y las pruebas del importador las ejercitan todas.
static GRAMMAR: LazyLock<Grammar> =
    LazyLock::new(|| Grammar::compile().expect("Gramáticas de cabecera integradas válidas"));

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
pub(super) struct Stamp {
    first: u16,
    second: u16,
    year: u16,
    hour: u16,
    minute: u16,
    seconds: u16,
}
/// Cabecera reconocida y el resto de su línea.
struct Header<'a> {
    shape: Shape,
    stamp: Stamp,
    rest: &'a str,
}
/// Resultado de leer un TXT completo.
pub(super) struct Export {
    pub(super) profile: Profile,
    pub(super) records: Vec<Record>,
    /// `None` si el archivo no demuestra el orden de día y mes.
    pub(super) order: Option<DateOrder>,
}

pub(super) fn parse(bytes: &[u8]) -> Result<Export, Rejection> {
    let text = decode(bytes)?;
    let text = text.strip_suffix('\n').unwrap_or(&text);
    let mut reader = Reader::default();
    for (index, line) in text.split('\n').enumerate() {
        reader.read_line(index + 1, line)?;
    }
    reader.finish()
}

/// Registros leídos hasta ahora y la forma que fijó la primera cabecera.
#[derive(Default)]
struct Reader {
    shape: Option<Shape>,
    records: Vec<Record>,
}
impl Reader {
    fn read_line(&mut self, number: usize, line: &str) -> Result<(), Rejection> {
        match header_of(line)? {
            Some(header) => self.open_record(number, line, &header),
            None => self.continue_record(number, line),
        }
    }
    /// Una cabecera empieza un registro con la misma forma que las anteriores.
    fn open_record(
        &mut self,
        number: usize,
        line: &str,
        header: &Header<'_>,
    ) -> Result<(), Rejection> {
        if self.shape.is_some_and(|shape| shape != header.shape) {
            return Err(Rejection::MixedProfiles);
        }
        self.shape = Some(header.shape);
        if self.records.len() == RECORD_LIMIT {
            return Err(Rejection::Count);
        }
        let rest = header.rest;
        let (label, body) = split_label(rest);
        let mut warnings = Vec::new();
        if rest.matches(LABEL_DELIMITER).count() > 1 {
            warnings.push(Warning::MultipleDelimiters);
        }
        if invisible(rest) {
            warnings.push(Warning::Invisible);
        }
        if markers::is_edited(body) {
            warnings.push(Warning::Edited);
        }
        self.records.push(Record {
            first_line: number,
            last_line: number,
            header: line[..line.len() - rest.len()].into(),
            label,
            text: body.into(),
            warnings,
            // En iOS, U+200E al inicio del cuerpo señala un aviso o
            // marcador escrito por la aplicación, no por la persona.
            manual_barrier: header.shape.profile == Profile::Ios && body.starts_with('\u{200e}'),
            identity: None,
            stamp: Some(header.stamp),
        });
        Ok(())
    }
    /// Una línea sin cabecera continúa el mensaje anterior.
    fn continue_record(&mut self, number: usize, line: &str) -> Result<(), Rejection> {
        if GRAMMAR.suspicious.is_match(line) {
            return Err(Rejection::Header);
        }
        let Some(record) = self.records.last_mut() else {
            return if line.is_empty() {
                Ok(())
            } else {
                Err(Rejection::OrphanLine)
            };
        };
        record.text.push('\n');
        record.text.push_str(line);
        record.last_line = number;
        note(&mut record.warnings, Warning::Continuation);
        if invisible(line) {
            note(&mut record.warnings, Warning::Invisible);
        }
        if markers::is_edited(line) {
            note(&mut record.warnings, Warning::Edited);
        }
        Ok(())
    }
    fn finish(mut self) -> Result<Export, Rejection> {
        let shape = self.shape.ok_or(Rejection::NoHeader)?;
        let order = proven_order(shape.year_first, &self.records)?;
        if let Some(order) = order {
            check_calendar(&mut self.records, order, false)?;
        }
        Ok(Export {
            profile: shape.profile,
            records: self.records,
            order,
        })
    }
}

/// Añade un aviso una sola vez.
fn note(warnings: &mut Vec<Warning>, warning: Warning) {
    if !warnings.contains(&warning) {
        warnings.push(warning);
    }
}

/// Etiqueta de quien escribe y cuerpo. Sin etiqueta la línea es un evento.
fn split_label(rest: &str) -> (Option<String>, &str) {
    match rest.split_once(LABEL_DELIMITER) {
        Some((label, body)) if !label.trim_matches(label_edge).is_empty() => {
            (Some(label.trim_matches(direction_mark).into()), body)
        }
        _ => (None, rest),
    }
}
fn label_edge(c: char) -> bool {
    c.is_whitespace() || direction_mark(c)
}

/// Cabecera de la línea, si tiene una de las formas admitidas.
fn header_of(line: &str) -> Result<Option<Header<'_>>, Rejection> {
    let (profile, captures) = if let Some(captures) = GRAMMAR.android.captures(line) {
        (Profile::Android, captures)
    } else if let Some(captures) = GRAMMAR.ios.captures(line) {
        (Profile::Ios, captures)
    } else {
        return Ok(None);
    };
    let Some((shape, stamp)) = read_header(profile, &captures)? else {
        return Ok(None);
    };
    let rest = captures.get(REST).map_or("", |rest| rest.as_str());
    Ok(Some(Header { shape, stamp, rest }))
}

/// Lee los campos de una cabecera. `None` si la línea no tiene una forma
/// admitida aunque la gramática general coincida.
fn read_header(
    profile: Profile,
    captures: &Captures<'_>,
) -> Result<Option<(Shape, Stamp)>, Rejection> {
    if captures[FIRST_SEPARATOR] != captures[SECOND_SEPARATOR] {
        return Ok(None);
    }
    let Some(year_first) = year_position(&captures[FIRST_FIELD], &captures[THIRD_FIELD]) else {
        return Ok(None);
    };
    let (first, second, year) = read_date(captures, year_first)?;
    let afternoon = captures
        .get(MERIDIEM)
        .map(|m| m.as_str().eq_ignore_ascii_case("p"));
    let (hour, minute, seconds) = read_time(captures, afternoon)?;
    Ok(Some((
        Shape {
            profile,
            separator: captures[FIRST_SEPARATOR].as_bytes()[0],
            year_first,
            comma: captures.get(COMMA).is_some(),
            meridiem: afternoon.is_some(),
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

/// `Some(true)` si el año va primero, `Some(false)` si va al final y `None`
/// si las longitudes de los campos no corresponden a ninguna fecha admitida.
fn year_position(first: &str, third: &str) -> Option<bool> {
    let year_first = first.len() == LONG_YEAR;
    let admitted = if year_first {
        third.len() <= DAY_OR_MONTH
    } else {
        first.len() <= DAY_OR_MONTH && matches!(third.len(), SHORT_YEAR | LONG_YEAR)
    };
    admitted.then_some(year_first)
}

/// Número de un grupo de captura; cero si el grupo es opcional y falta.
fn number(captures: &Captures<'_>, group: usize) -> Result<u16, Rejection> {
    captures
        .get(group)
        .map_or("0", |digits| digits.as_str())
        .parse()
        .map_err(|_| Rejection::Date)
}

/// Los dos campos que acompañan al año, en el orden escrito, y el año.
fn read_date(captures: &Captures<'_>, year_first: bool) -> Result<(u16, u16, u16), Rejection> {
    if year_first {
        return Ok((
            number(captures, SECOND_FIELD)?,
            number(captures, THIRD_FIELD)?,
            number(captures, FIRST_FIELD)?,
        ));
    }
    let year = number(captures, THIRD_FIELD)?;
    let year = if captures[THIRD_FIELD].len() == SHORT_YEAR {
        CENTURY + year
    } else {
        year
    };
    Ok((
        number(captures, FIRST_FIELD)?,
        number(captures, SECOND_FIELD)?,
        year,
    ))
}

/// Hora en reloj de 24 horas. `afternoon` es `None` si la cabecera no lleva
/// indicador a. m./p. m.
fn read_time(
    captures: &Captures<'_>,
    afternoon: Option<bool>,
) -> Result<(u16, u16, u16), Rejection> {
    let (mut hour, minute, seconds) = (
        number(captures, HOUR)?,
        number(captures, MINUTE)?,
        number(captures, SECONDS)?,
    );
    if let Some(afternoon) = afternoon {
        if !(1..=HALF_DAY).contains(&hour) {
            return Err(Rejection::Date);
        }
        hour = hour % HALF_DAY + if afternoon { HALF_DAY } else { 0 };
    }
    if hour > LAST_HOUR || minute > LAST_MINUTE || seconds > LAST_SECOND {
        return Err(Rejection::Date);
    }
    Ok((hour, minute, seconds))
}

/// Orden de día y mes que demuestra el propio archivo, si lo demuestra.
fn proven_order(year_first: bool, records: &[Record]) -> Result<Option<DateOrder>, Rejection> {
    if year_first {
        return Ok(Some(DateOrder::YearFirst));
    }
    let stamps = || records.iter().filter_map(|record| record.stamp);
    // Solo decide una prueba del propio archivo: un campo mayor que 12
    // no puede ser un mes. Sin ella, decide la persona.
    Ok(
        match (
            stamps().any(|stamp| stamp.first > MONTHS),
            stamps().any(|stamp| stamp.second > MONTHS),
        ) {
            (true, true) => return Err(Rejection::DateOrder),
            (true, false) => Some(DateOrder::DayMonth),
            (false, true) => Some(DateOrder::MonthDay),
            // Si ambos campos coinciden siempre, el orden no cambia nada.
            (false, false) if stamps().all(|stamp| stamp.first == stamp.second) => {
                Some(DateOrder::DayMonth)
            }
            (false, false) => None,
        },
    )
}

/// Los dos primeros campos de la primera fecha cuyo orden cambia la lectura.
pub(super) fn undecided_date(records: &[Record]) -> Option<(u16, u16)> {
    records
        .iter()
        .filter_map(|record| record.stamp)
        .find(|stamp| stamp.first != stamp.second)
        .map(|stamp| (stamp.first, stamp.second))
}

/// Valida el calendario y marca los retrocesos con el orden ya fijado.
/// `by_person` indica que el orden lo eligió la persona y no el archivo.
pub(super) fn check_calendar(
    records: &mut [Record],
    order: DateOrder,
    by_person: bool,
) -> Result<(), Rejection> {
    let mut last = None;
    for record in records {
        let Some(stamp) = record.stamp else { continue };
        let (day, month) = match order {
            DateOrder::DayMonth => (stamp.first, stamp.second),
            DateOrder::MonthDay | DateOrder::YearFirst => (stamp.second, stamp.first),
        };
        if !valid_date(day, month, stamp.year) {
            return Err(Rejection::Date);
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
        if by_person && stamp.first != stamp.second {
            record.warnings.push(Warning::AmbiguousDate);
        }
        if last.is_some_and(|previous| time < previous) {
            record.warnings.push(Warning::ClockBackwards);
        }
        last = Some(time);
    }
    Ok(())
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
