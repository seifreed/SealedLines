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
    // Lo que demuestra el archivo no se puede cambiar a mano.
    let revision = session.revision;
    assert!(matches!(
        session.set_date_order(DateOrder::DayMonth),
        Err(ImportError::DateOrder)
    ));
    assert_eq!(session.revision, revision);
    assert_eq!(session.date_order(), Some(DateOrder::MonthDay));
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

/// Cada mes tiene su último día y ninguno más, y febrero el suyo según el
/// año sea bisiesto o no; fuera de eso no hay ni mes trece ni día, mes o año
/// cero.
#[test]
fn imp05_every_month_ends_on_its_own_last_day() {
    use super::calendar::valid_date;
    let last_days = [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    for (month, last) in (1..).zip(last_days) {
        assert!(valid_date(1, month, 2026), "{month}");
        assert!(valid_date(last, month, 2026), "{month}");
        assert!(!valid_date(last + 1, month, 2026), "{month}");
    }
    for (year, last) in [(2024, 29), (2000, 29), (2100, 28), (2026, 28)] {
        assert!(valid_date(last, 2, year), "{year}");
        assert!(!valid_date(last + 1, 2, year), "{year}");
    }
    assert!(valid_date(1, 1, 1));
    for (day, month, year) in [(0, 1, 2026), (1, 0, 2026), (1, 13, 2026), (1, 1, 0)] {
        assert!(!valid_date(day, month, year), "{day}/{month}/{year}");
    }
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
        assert!(
            matches!(
                ImportSession::parse(text.as_bytes()),
                Err(ImportError::Header)
            ),
            "{header}"
        );
    }
}

/// Si el orden indicado diera una fecha imposible, la respuesta se rechaza
/// entera: ni orden, ni revisión nueva, ni avisos a medias.
#[test]
fn imp21_answer_that_gives_an_impossible_date_changes_nothing() {
    let mut session = parse(UNPROVEN);
    // La lectura ya no deja pasar un campo a cero: se fuerza desde dentro.
    session.records[1].stamp.as_mut().unwrap().first = 0;
    let revision = session.revision;
    assert!(matches!(
        session.set_date_order(DateOrder::MonthDay),
        Err(ImportError::Header)
    ));
    assert_eq!(session.date_order(), None);
    assert!(!session.date_order_by_person());
    assert_eq!(session.revision, revision);
    assert!(session.records().iter().all(|r| r.warnings.is_empty()));
    assert!(matches!(
        session.review_range(1, 2),
        Err(ImportError::DateOrder)
    ));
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
