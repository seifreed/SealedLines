//! Exportación JSON de un chat de Telegram.
use super::*;

#[test]
fn imp23_telegram_single_chat_json() {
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
    let mut session = ImportSession::parse_telegram(include_bytes!(
        "../../../../../examples/telegram/result.json"
    ))
    .unwrap();
    assert_eq!(session.date_order(), Some(DateOrder::YearFirst));
    assert_eq!(session.date_question(), None);
    assert!(session.set_date_order(DateOrder::DayMonth).is_err());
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

fn telegram_identities_and_clock() {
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
}

fn telegram_non_text_content_is_a_barrier() {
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
        let service = message("").replace(r#""type":"message""#, &format!(r#""type":"{kind}""#));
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
}

fn telegram_invalid_json_is_rejected() {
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
}

fn telegram_depth_is_bounded() {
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
}

fn telegram_encoding_control_and_size() {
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
}

fn telegram_record_count_is_bounded() {
    // Recuento: 50 000 mensajes cargan y uno más se rechaza entero.
    let short = r#"{"type":"message","from":"I","text":"t"}"#;
    let many = |n: usize| vec![short; n].join(",");
    assert_eq!(telegram(&many(50_000)).unwrap().records().len(), 50_000);
    assert!(matches!(telegram(&many(50_001)), Err(ImportError::Count)));
}

#[test]
fn imp24_telegram_strict_limits_and_negative_cases() {
    telegram_identities_and_clock();
    telegram_non_text_content_is_a_barrier();
    telegram_invalid_json_is_rejected();
    telegram_depth_is_bounded();
    telegram_encoding_control_and_size();
    telegram_record_count_is_bounded();
}
