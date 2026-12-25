//! Exportación JSON de un chat de Telegram: contrato de las muestras y lectura.
use super::*;

/// La muestra de un chat exportado.
fn sample_chat() -> ImportSession {
    ImportSession::parse_telegram(include_bytes!(
        "../../../../../examples/telegram/result.json"
    ))
    .unwrap()
}

#[test]
fn imp23_telegram_samples_match_their_expected_contract() {
    let expected: serde_json::Value = serde_json::from_slice(include_bytes!(
        "../../../../../examples/telegram/esperado.json"
    ))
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
}

#[test]
fn imp23_telegram_dates_are_year_first_and_never_asked_or_changed() {
    let mut session = sample_chat();
    assert_eq!(session.date_order(), Some(DateOrder::YearFirst));
    assert_eq!(session.date_question(), None);
    assert_eq!(
        session.set_date_order(DateOrder::DayMonth),
        Err(ImportError::DateOrder)
    );
    assert_eq!(session.date_order(), Some(DateOrder::YearFirst));
}

#[test]
fn imp23_telegram_formatted_text_is_joined_literally_with_its_warnings() {
    let mut session = sample_chat();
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
}

#[test]
fn imp23_telegram_captioned_photo_keeps_its_text_but_is_a_barrier() {
    let mut session = sample_chat();
    // La foto con pie conserva su texto en la revisión, pero es barrera.
    assert_eq!(session.records()[4].text, "Foto ficticia del cartel.");
    assert!(matches!(
        session.review_range(4, 5),
        Err(ImportError::Barrier)
    ));
}

#[test]
fn imp24_telegram_single_text_message_is_one_record() {
    assert_eq!(telegram(&message("")).unwrap().records().len(), 1);
}

#[test]
fn imp24_telegram_namesakes_with_different_ids_do_not_share_an_alias() {
    // Homónimos con identificador distinto no comparten alias.
    let other = message("").replace("user1", "user2");
    let mut session = telegram(&format!("{},{other}", message(""))).unwrap();
    let review = session.review_range(1, 2).unwrap();
    assert_eq!(review.rows()[1].alias, "B");
    assert!(review.warnings().contains(&Warning::SimilarLabels));
}

#[test]
fn imp24_telegram_numeric_id_is_read_and_clock_going_back_warns() {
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
}

/// Cada mensaje es un registro numerado desde 1, que es lo que la revisión
/// cita; dos mensajes del mismo segundo no son un reloj que retrocede.
#[test]
fn imp23_telegram_records_are_numbered_from_one_and_equal_dates_are_in_order() {
    let session = telegram(&format!("{0},{0},{0}", message(""))).unwrap();
    let numbers: Vec<_> = session
        .records()
        .iter()
        .map(|record| (record.first_line, record.last_line))
        .collect();
    assert_eq!(numbers, [(1, 1), (2, 2), (3, 3)]);
    assert!(session.records().iter().all(|r| r.warnings.is_empty()));
}
