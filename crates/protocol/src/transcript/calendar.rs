//! Calendario de un TXT: qué orden tienen el día y el mes de sus cabeceras,
//! si el archivo lo demuestra, y qué fechas son válidas o retroceden.
use super::{DateOrder, Record, Rejection, Warning};

/// Meses del año: un campo mayor no puede ser un mes.
const MONTHS: u16 = 12;

/// Campos de una cabecera tal como están escritos, antes de fijar el orden.
#[derive(Clone, Copy)]
pub(super) struct Stamp {
    /// Primer campo de la fecha: día o mes.
    pub(super) first: u16,
    /// Segundo campo de la fecha: mes o día.
    pub(super) second: u16,
    /// Año, con su siglo.
    pub(super) year: u16,
    /// Hora, minutos y segundos en reloj de 24 horas.
    pub(super) clock: (u16, u16, u16),
}
/// La fecha existe en el calendario gregoriano. Que el día y el año no son
/// cero ya lo exigió la lectura de la cabecera ([`fields_exist`]), antes de
/// saber el orden: aquí solo queda que el mes exista y el día quepa en él.
fn valid_date(day: u16, month: u16, year: u16) -> bool {
    let leap = year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400));
    let days = match month {
        2 if leap => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        _ => 0,
    };
    day <= days
}

/// Orden de día y mes que demuestra el propio archivo, si lo demuestra.
pub(super) fn proven_order(
    year_first: bool,
    records: &[Record],
) -> Result<Option<DateOrder>, Rejection> {
    if year_first {
        return Ok(Some(DateOrder::YearFirst));
    }
    let stamps = || records.iter().filter_map(|record| record.stamp);
    // Solo decide una prueba del propio archivo: un campo mayor que 12
    // no puede ser un mes. Sin ella, decide la persona.
    let day_first = stamps().any(|stamp| stamp.first > MONTHS);
    let month_first = stamps().any(|stamp| stamp.second > MONTHS);
    match (day_first, month_first) {
        (true, true) => Err(Rejection::DateOrder),
        (true, false) => Ok(Some(DateOrder::DayMonth)),
        (false, true) => Ok(Some(DateOrder::MonthDay)),
        // Si ambos campos coinciden siempre, el orden no cambia nada.
        (false, false) if stamps().all(|stamp| stamp.first == stamp.second) => {
            Ok(Some(DateOrder::DayMonth))
        }
        (false, false) => Ok(None),
    }
}

/// Los dos primeros campos de la primera fecha cuyo orden cambia la lectura.
pub(super) fn undecided_date(records: &[Record]) -> Option<(u16, u16)> {
    records
        .iter()
        .filter_map(|record| record.stamp)
        .find(|stamp| stamp.first != stamp.second)
        .map(|stamp| (stamp.first, stamp.second))
}

/// Día y mes de una cabecera según el orden de sus campos.
fn day_and_month(stamp: Stamp, order: DateOrder) -> (u16, u16) {
    match order {
        DateOrder::DayMonth => (stamp.first, stamp.second),
        DateOrder::MonthDay | DateOrder::YearFirst => (stamp.second, stamp.first),
    }
}

/// Ningún campo de la fecha es cero: ni día, ni mes, ni año, sea cual sea el
/// orden. Se comprueba al leer la cabecera, antes de saber el orden.
pub(super) fn fields_exist(stamp: Stamp) -> bool {
    stamp.first > 0 && stamp.second > 0 && stamp.year > 0
}

/// Todas las fechas existen con el orden que demuestra el archivo. Se
/// comprueba antes de anotar nada: si una no existe, ningún registro queda
/// marcado a medias.
pub(super) fn check_calendar(records: &[Record], order: DateOrder) -> Result<(), Rejection> {
    let dated = |stamp: Stamp| {
        let (day, month) = day_and_month(stamp, order);
        valid_date(day, month, stamp.year)
    };
    if records.iter().filter_map(|record| record.stamp).all(dated) {
        Ok(())
    } else {
        Err(Rejection::Date)
    }
}

/// Marca los retrocesos con el orden ya fijado, y las fechas cuya lectura
/// depende de él si lo eligió la persona (`by_person`) y no el archivo.
pub(super) fn mark_calendar(records: &mut [Record], order: DateOrder, by_person: bool) {
    let mut last = None;
    let stamped = records
        .iter_mut()
        .filter_map(|record| record.stamp.map(|stamp| (record, stamp)));
    for (record, stamp) in stamped {
        let (day, month) = day_and_month(stamp, order);
        let time = (stamp.year, month, day, stamp.clock);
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
}
