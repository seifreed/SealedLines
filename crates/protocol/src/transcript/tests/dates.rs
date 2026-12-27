//! Orden de las fechas: lo prueba el archivo o se pregunta.
use super::*;

/// Dos fechas que ningún campo mayor que 12 ordena.
const UNPROVEN: &str = "1/2/26, 9:15 - Iris: Uno\n2/1/26, 9:15 - Iris: Dos";

#[test]
fn imp05_date_without_proof_of_order_is_asked_before_review() {
    // Sin un campo mayor que 12 el archivo no demuestra el orden: se pregunta.
    let mut session = parse("3/4/26, 9:15 - Iris: Texto");
    assert_eq!(session.date_order(), None);
    assert_eq!(session.date_question(), Some((3, 4)));
    assert!(matches!(
        session.review_range(1, 1),
        Err(ImportError::DateOrder)
    ));
}

#[test]
fn imp05_order_chosen_by_the_person_allows_review_with_a_warning() {
    let mut session = parse("3/4/26, 9:15 - Iris: Texto");
    session.set_date_order(DateOrder::DayMonth).unwrap();
    assert_eq!(session.date_order(), Some(DateOrder::DayMonth));
    assert!(
        session.records[0]
            .warnings
            .contains(&Warning::AmbiguousDate)
    );
    assert!(session.review_range(1, 1).is_ok());
}

#[test]
fn imp21_field_above_twelve_decides_the_whole_file_without_asking() {
    // Un campo mayor que 12 en cualquier cabecera decide todo el archivo.
    let session = parse("3/4/26, 9:15 - Iris: Uno\n25/4/26, 9:15 - Iris: Dos");
    assert_eq!(session.date_order(), Some(DateOrder::DayMonth));
    assert!(!session.date_order_by_person());
    assert_eq!(session.date_question(), None);
    assert!(session.records().iter().all(|r| r.warnings.is_empty()));
}

#[test]
fn imp21_order_proven_by_the_file_cannot_be_changed_by_hand() {
    let mut session = parse("3/4/26, 9:15 - Iris: Uno\n3/25/26, 9:15 - Iris: Dos");
    assert_eq!(session.date_order(), Some(DateOrder::MonthDay));
    // Lo que demuestra el archivo no se puede cambiar a mano, y el intento
    // no cuenta como un cambio: la revisión de un tramo hecha antes sigue
    // siendo la última y se acepta.
    let review = session.review_range(1, 2).unwrap();
    assert_eq!(
        session.set_date_order(DateOrder::DayMonth),
        Err(ImportError::DateOrder)
    );
    assert_eq!(session.date_order(), Some(DateOrder::MonthDay));
    assert!(!session.date_order_by_person());
    let accepted = session.accept(&review, crate::test_support::ALL_CONFIRMED);
    assert_eq!(accepted.map(|rows| rows.len()), Ok(2));
}

#[test]
fn imp21_equal_day_and_month_everywhere_is_not_asked() {
    // Si día y mes coinciden siempre, el orden no cambia nada: no se pregunta.
    let mut session = parse("5/5/26, 9:15 - Iris: Uno\n6/6/26, 9:15 - Iris: Dos");
    assert_eq!(session.date_order(), Some(DateOrder::DayMonth));
    assert!(session.review_range(1, 2).unwrap().warnings().is_empty());
}

#[test]
fn imp21_unproven_order_is_asked_and_warns_nothing_yet() {
    // Sin prueba: se pregunta, y aún no se avisa de nada.
    let text = UNPROVEN;
    let session = parse(text);
    assert_eq!(session.date_order(), None);
    assert_eq!(session.date_question(), Some((1, 2)));
    assert!(session.records().iter().all(|r| r.warnings.is_empty()));
}

#[test]
fn imp21_answer_changes_the_reading_and_marks_the_review_ambiguous() {
    let mut session = parse(UNPROVEN);
    session.set_date_order(DateOrder::DayMonth).unwrap();
    // 1 de febrero y después 2 de enero: retrocede.
    assert!(
        session.records()[1]
            .warnings
            .contains(&Warning::ClockBackwards)
    );
    let stale = session.review_range(1, 2).unwrap();
    assert!(stale.warnings().contains(&Warning::AmbiguousDate));
}

/// La pregunta sigue disponible después de responderla, para cambiar la
/// respuesta; cuando el orden lo prueba el archivo, no hay pregunta.
#[test]
fn imp21_question_stays_open_after_the_answer_and_closed_when_the_file_proves_it() {
    let mut session = parse(UNPROVEN);
    session.set_date_order(DateOrder::MonthDay).unwrap();
    assert_eq!(session.date_question(), Some((1, 2)));
    let proven = parse("21/12/26, 9:15 - Iris: Uno\n1/2/26, 9:15 - Iris: Dos");
    assert_eq!(proven.date_order(), Some(DateOrder::DayMonth));
    assert_eq!(proven.date_question(), None);
}

#[test]
fn imp21_changing_the_answer_rereads_the_file_and_invalidates_the_review() {
    let mut session = parse(UNPROVEN);
    session.set_date_order(DateOrder::DayMonth).unwrap();
    let stale = session.review_range(1, 2).unwrap();
    // Cambiar la respuesta invalida la revisión anterior.
    session.set_date_order(DateOrder::MonthDay).unwrap();
    assert_eq!(session.date_order(), Some(DateOrder::MonthDay));
    assert!(session.date_order_by_person());
    assert!(
        !session.records()[1]
            .warnings
            .contains(&Warning::ClockBackwards)
    );
    assert!(matches!(
        session.accept(&stale, crate::test_support::ALL_CONFIRMED),
        Err(ImportError::Review)
    ));
}

/// Cada respuesta vuelve a anotar las fechas desde cero: el aviso de fecha
/// ambigua consta una vez por registro, no una por respuesta.
#[test]
fn imp21_changing_the_answer_does_not_repeat_the_ambiguous_date_warning() {
    let mut session = parse(UNPROVEN);
    session.set_date_order(DateOrder::DayMonth).unwrap();
    session.set_date_order(DateOrder::MonthDay).unwrap();
    for record in session.records() {
        let ambiguous = record
            .warnings
            .iter()
            .filter(|warning| **warning == Warning::AmbiguousDate)
            .count();
        assert_eq!(ambiguous, 1);
    }
}

/// Cabecera con esa fecha, con el día primero o con el año primero, y un
/// mensaje cualquiera.
fn dated(day: u16, month: u16, year: u16, year_first: bool) -> String {
    let date = if year_first {
        format!("{year:04}/{month:02}/{day:02}")
    } else {
        format!("{day:02}/{month:02}/{year:04}")
    };
    format!("{date}, 10:00 - Ana: uno")
}

/// Cada mes tiene su último día y ninguno más, y febrero el suyo según el
/// año sea bisiesto o no. Se lee por la entrada: un día mayor que 12, o el
/// año delante, fijan el orden, y el archivo con una fecha que no existe se
/// rechaza al leerlo.
#[test]
fn imp05_every_month_ends_on_its_own_last_day() {
    let last_days = [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    let months = (1..)
        .zip(last_days)
        .map(|(month, last)| (month, last, 2026));
    let februaries = [(2024, 29), (2000, 29), (2100, 28), (1900, 28), (2026, 28)];
    let februaries = februaries.map(|(year, last)| (2, last, year));
    for (month, last, year) in months.chain(februaries) {
        for year_first in [false, true] {
            let read = parse(&dated(last, month, year, year_first));
            assert_eq!(read.records().len(), 1, "{last}/{month}/{year}");
            let past = dated(last + 1, month, year, year_first);
            assert_header_rejected(&past, "date");
        }
    }
}

/// Con el año delante el segundo campo es el mes, sea cual sea: uno mayor
/// que doce no es un mes, y no se toma por un día.
#[test]
fn imp05_month_past_december_does_not_exist_when_the_year_comes_first() {
    assert_eq!(parse(&dated(1, 12, 2026, true)).records().len(), 1);
    assert_header_rejected(&dated(1, 13, 2026, true), "date");
}

/// El año uno existe: solo el cero no.
#[test]
fn imp05_date_in_the_year_one_is_read() {
    let session = parse("03/05/0001, 10:00 - Ana: uno");
    assert_eq!(session.records().len(), 1);
    assert_eq!(session.date_question(), Some((3, 5)));
}

/// Una fecha cuyo día y mes coinciden se lee igual con cualquier orden: la
/// respuesta de la persona no la vuelve ambigua.
#[test]
fn imp21_date_with_equal_day_and_month_is_not_ambiguous_whatever_the_answer() {
    let mut session = parse("1/2/26, 9:15 - Iris: Uno\n3/3/26, 9:15 - Iris: Dos");
    session.set_date_order(DateOrder::DayMonth).unwrap();
    assert_eq!(session.records()[0].warnings, [Warning::AmbiguousDate]);
    assert!(session.records()[1].warnings.is_empty());
}

/// Un día, un mes o un año a cero no existen: el archivo se rechaza al
/// leerlo, antes de preguntar ningún orden.
#[test]
fn imp05_date_with_a_zero_field_is_rejected_when_read() {
    for header in [
        "00/05/24, 10:00",
        "05/00/24, 10:00",
        "03/05/0000, 10:00",
        "0000/05/03, 10:00",
    ] {
        let text = format!("{header} - Ana: uno\n03/05/24, 10:01 - Luis: dos");
        assert_header_rejected(&text, "date");
    }
}

/// La persona solo elige el orden cuando ningún campo del archivo pasa de
/// 12, así que con cualquiera de los dos todas las fechas existen: las dos
/// respuestas se aceptan, también en los días que no tienen todos los meses.
#[test]
fn imp21_either_answer_gives_dates_that_exist() {
    for order in [DateOrder::DayMonth, DateOrder::MonthDay] {
        let mut session = parse("12/2/26, 9:15 - Iris: Uno\n2/12/26, 9:15 - Iris: Dos");
        assert_eq!(session.date_order(), None);
        assert_eq!(session.set_date_order(order), Ok(()));
        assert_eq!(session.date_order(), Some(order));
        assert!(session.review_range(1, 2).is_ok(), "{order:?}");
    }
}

/// Un año de dos cifras es de este siglo: el cambio de año no es un reloj
/// que retrocede.
#[test]
fn imp05_two_digit_year_is_of_this_century_and_new_year_is_in_order() {
    let session = parse("31/12/25, 23:59 - Iris: Uno\n13/1/26, 0:01 - Iris: Dos");
    let years: Vec<_> = session
        .records
        .iter()
        .map(|record| record.stamp.unwrap().year)
        .collect();
    assert_eq!(years, [2025, 2026]);
    assert!(session.records().iter().all(|r| r.warnings.is_empty()));
}

/// El día cuenta al ordenar: a la misma hora, un mensaje de un día anterior
/// del mismo mes retrocede, y uno del día siguiente no.
#[test]
fn imp21_earlier_day_of_the_same_month_at_the_same_time_goes_backwards() {
    let session = parse(
        "22/12/26, 9:15 - Iris: Uno\n21/12/26, 9:15 - Iris: Dos\n22/12/26, 9:15 - Iris: Tres",
    );
    assert_eq!(session.date_order(), Some(DateOrder::DayMonth));
    let backwards: Vec<_> = session
        .records()
        .iter()
        .map(|record| record.warnings.contains(&Warning::ClockBackwards))
        .collect();
    assert_eq!(backwards, [false, true, false]);
}
