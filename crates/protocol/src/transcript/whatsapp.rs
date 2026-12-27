//! TXT de «Exportar chat» de WhatsApp: gramática de las cabeceras y lectura
//! línea a línea. El orden de las fechas lo resuelve `calendar`.
use super::{
    DateOrder, Profile, Record, Rejection, Warning,
    calendar::{Stamp, check_calendar, fields_exist, mark_calendar, proven_order},
    decode, direction_mark, invisible, label_edge, markers,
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
/// Horas de cada mitad del día en un reloj de doce horas.
const HALF_DAY: u16 = 12;
const LAST_HOUR: u16 = 23;
const LAST_MINUTE: u16 = 59;
const LAST_SECOND: u16 = 59;
/// Separador entre la etiqueta de quien escribe y el cuerpo.
const LABEL_DELIMITER: &str = ": ";

/// Gramáticas de cabecera, compiladas una vez. Cada una se aplica a una
/// línea ya separada del archivo, sin saltos dentro: el último grupo se lleva
/// todo lo que sigue a la fecha, y no hace falta anclar el final.
pub(super) struct Grammar {
    android: Regex,
    ios: Regex,
    /// Línea que parece una cabecera sin serlo: se rechaza en vez de adjuntarse.
    /// Lleve las marcas de dirección que lleve delante: una cabecera admite
    /// hasta dos, y con más la línea tampoco se pega al mensaje anterior.
    suspicious: Regex,
}
impl Grammar {
    pub(super) fn compile() -> Result<Self, regex::Error> {
        Ok(Self {
            android: Regex::new(&format!(
                r"^[\x{{200e}}\x{{200f}}]{{0,2}}{DATE_TIME} - (.*)"
            ))?,
            ios: Regex::new(&format!(
                r"^[\x{{200e}}\x{{200f}}]{{0,2}}\[{DATE_TIME}\] (.*)"
            ))?,
            suspicious: Regex::new(
                r"^[\x{200e}\x{200f}]*\[?[0-9]{1,4}[/.-][0-9]{1,4}[/.-][0-9]{1,4}[, \x{a0}\x{202f}][ ]*[0-9]{1,4}:",
            )?,
        })
    }
}
#[expect(
    clippy::expect_used,
    reason = "las tres expresiones son constantes del binario y la prueba `embedded_grammar_compiles` falla si alguna no compila: aquí no llega ninguna entrada del usuario"
)]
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
/// Cabecera reconocida: su texto literal y el resto de la línea.
struct Header<'a> {
    shape: Shape,
    stamp: Stamp,
    text: &'a str,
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
            Some(header) => self.open_record(number, &header),
            None => self.continue_record(number, line),
        }
    }
    /// Una cabecera empieza un registro con la misma forma que las anteriores.
    fn open_record(&mut self, number: usize, header: &Header<'_>) -> Result<(), Rejection> {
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
            header: header.text.into(),
            label,
            text: body.into(),
            warnings,
            // En iOS, U+200E al inicio del cuerpo señala un aviso o
            // marcador escrito por la aplicación, no por la persona.
            barred: header.shape.profile == Profile::Ios && body.starts_with('\u{200e}'),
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
            return line.is_empty().ok_or(Rejection::OrphanLine);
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
            check_calendar(&self.records, order)?;
            mark_calendar(&mut self.records, order, false);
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
    let rest = group(&captures, REST);
    let text = line.strip_suffix(rest).unwrap_or(line);
    Ok(Some(Header {
        shape,
        stamp,
        text,
        rest,
    }))
}

/// Lee los campos de una cabecera. `None` si la línea no tiene una forma
/// admitida aunque la gramática general coincida.
fn read_header(
    profile: Profile,
    captures: &Captures<'_>,
) -> Result<Option<(Shape, Stamp)>, Rejection> {
    let separator = group(captures, FIRST_SEPARATOR);
    if separator != group(captures, SECOND_SEPARATOR) {
        return Ok(None);
    }
    let fields = (group(captures, FIRST_FIELD), group(captures, THIRD_FIELD));
    let Some(year_first) = year_position(fields.0, fields.1) else {
        return Ok(None);
    };
    let (first, second, year) = read_date(captures, year_first)?;
    let afternoon = captures
        .get(MERIDIEM)
        .map(|m| m.as_str().eq_ignore_ascii_case("p"));
    let clock = read_time(captures, afternoon)?;
    Ok(Some((
        Shape {
            profile,
            separator: separator.bytes().next().unwrap_or_default(),
            year_first,
            comma: captures.get(COMMA).is_some(),
            meridiem: afternoon.is_some(),
        },
        dated(Stamp {
            first,
            second,
            year,
            clock,
        })?,
    )))
}

/// La fecha de una cabecera, si ninguno de sus campos es cero: un día, un mes
/// o un año a cero no existen con ningún orden, y el archivo se rechaza aquí
/// en lugar de esperar a que alguien fije el orden.
fn dated(stamp: Stamp) -> Result<Stamp, Rejection> {
    if fields_exist(stamp) {
        Ok(stamp)
    } else {
        Err(Rejection::Date)
    }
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

/// Texto de un grupo de captura; vacío si el grupo no participa en la
/// coincidencia. Ninguna lectura de un grupo puede detener el programa.
fn group<'a>(captures: &Captures<'a>, group: usize) -> &'a str {
    captures.get(group).map_or("", |found| found.as_str())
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
    let year = if group(captures, THIRD_FIELD).len() == SHORT_YEAR {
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
