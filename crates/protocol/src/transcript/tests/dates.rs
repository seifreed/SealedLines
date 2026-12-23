//! Orden de las fechas: lo prueba el archivo o se pregunta.
use super::*;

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
        session.set_date_order(DateOrder::DayMonth),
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
    session.set_date_order(DateOrder::DayMonth).unwrap();
    // 1 de febrero y después 2 de enero: retrocede.
    assert!(
        session.records()[1]
            .warnings
            .contains(&Warning::ClockBackwards)
    );
    let stale = session.review_range(1, 2).unwrap();
    assert!(stale.warnings().contains(&Warning::AmbiguousDate));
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
        session.accept(&stale, Confirmations::ALL),
        Err(ImportError::Review)
    ));
}
