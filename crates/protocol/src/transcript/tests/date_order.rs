//! Orden de fecha que indica la persona: qué respuestas no puede dar, y que
//! cada rechazo deja su aviso con su motivo y no cambia nada.
use super::*;
use sealedlines_diagnostics::testing::{capture, named};

/// El orden se rechaza con un único aviso de ese motivo.
fn assert_refused(session: &mut ImportSession, order: DateOrder, reason: &str) {
    let (result, events) = capture(|| session.set_date_order(order));
    assert_eq!(result, Err(ImportError::DateOrder), "{reason}");
    assert_eq!(events.len(), 1, "{events:?}");
    let refused = named(&events, "import.date_order_rejected");
    assert_eq!(refused.len(), 1, "{reason}");
    assert_eq!(refused[0]["level"], "WARN");
    assert_eq!(refused[0]["error_code"], "IMP_DATE_ORDER");
    assert_eq!(refused[0]["reason"], reason);
}

/// El año primero no es una respuesta: no es ambiguo y lo demuestra el
/// archivo. Pedirlo se rechaza y se dice, y la pregunta sigue abierta.
#[test]
fn person_cannot_answer_that_the_year_comes_first() {
    let mut session = parse("1/2/26, 9:15 - Iris: Uno");
    assert_eq!(session.date_order(), None);
    assert_refused(&mut session, DateOrder::YearFirst, "not_a_choice");
    assert_eq!(session.date_order(), None);
    assert!(!session.date_order_by_person());
    assert_eq!(session.date_question(), Some((1, 2)));
    // La respuesta que sí puede dar sigue valiendo.
    assert_eq!(session.set_date_order(DateOrder::MonthDay), Ok(()));
    assert_eq!(session.date_order(), Some(DateOrder::MonthDay));
}

/// Tampoco es una respuesta cuando la persona ya contestó: no sustituye a
/// la suya.
#[test]
fn year_first_does_not_replace_the_answer_the_person_gave() {
    let mut session = parse("1/2/26, 9:15 - Iris: Uno");
    session.set_date_order(DateOrder::DayMonth).unwrap();
    assert_refused(&mut session, DateOrder::YearFirst, "not_a_choice");
    assert_eq!(session.date_order(), Some(DateOrder::DayMonth));
    assert!(session.date_order_by_person());
}

/// Lo que el archivo demuestra no lo cambia la persona, y el motivo es otro.
#[test]
fn person_cannot_change_the_order_the_file_proves() {
    let mut session = parse("21/12/26, 9:15 - Iris: Uno");
    assert_eq!(session.date_order(), Some(DateOrder::DayMonth));
    for order in [DateOrder::MonthDay, DateOrder::DayMonth] {
        assert_refused(&mut session, order, "fixed_by_file");
    }
    assert_eq!(session.date_order(), Some(DateOrder::DayMonth));
    assert!(!session.date_order_by_person());
}
