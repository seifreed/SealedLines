//! Telegram: lo que es barrera, JSON inválido y límites.
use super::*;

#[test]
fn imp24_telegram_non_text_content_is_a_barrier() {
    // Contenido que no es solo texto: barrera, nunca texto inventado.
    for extra in [
        r#","photo":"(File not included. Change data exporting settings to download.)""#,
        r#","file":"f","media_type":"voice_message""#,
        // El tipo de multimedia sin su archivo también lo es.
        r#","media_type":"sticker""#,
        r#","file":"f""#,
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
}

#[test]
fn imp24_telegram_service_and_unsupported_messages_are_barriers() {
    for kind in ["service", "unsupported"] {
        let service = message("").replace(r#""type":"message""#, &format!(r#""type":"{kind}""#));
        assert!(telegram(&service).unwrap().records()[0].is_barrier());
    }
}

#[test]
fn imp24_telegram_message_without_author_is_a_barrier() {
    let anonymous = message("").replace(r#""from":"Iris""#, r#""from":null"#);
    assert!(telegram(&anonymous).unwrap().records()[0].is_barrier());
}

/// Un autor desmedido o con caracteres de control no es un autor
/// interpretable: el mensaje es barrera. El más largo que cabe sí lo es.
#[test]
fn imp24_telegram_message_whose_author_is_oversized_or_has_controls_is_a_barrier() {
    let with_author = |author: &str| message("").replace("Iris", author);
    for (author, case) in [
        ("a".repeat(257), "257 bytes"),
        (r"Ir\nis".into(), "salto de línea"),
        (r"Ir\u0007is".into(), "campana"),
        (r"Ir\u0085is".into(), "control C1"),
    ] {
        let session = telegram(&with_author(&author)).unwrap();
        assert!(session.records()[0].is_barrier(), "{case}");
        assert_eq!(session.records()[0].label, None, "{case}");
    }
    // Un autor en blanco tampoco nombra a nadie.
    let session = telegram(&with_author("   ")).unwrap();
    assert_eq!(session.records()[0].label, None);
    let session = telegram(&with_author(&"a".repeat(256))).unwrap();
    assert!(!session.records()[0].is_barrier());
    assert_eq!(session.records()[0].label, Some("a".repeat(256)));
    // El límite cuenta bytes: 128 letras de dos bytes caben y 129 no,
    // aunque sean muchos menos de 256 caracteres.
    let session = telegram(&with_author(&"ñ".repeat(128))).unwrap();
    assert_eq!(session.records()[0].label, Some("ñ".repeat(128)));
    let session = telegram(&with_author(&"ñ".repeat(129))).unwrap();
    assert_eq!(session.records()[0].label, None);
    assert!(session.records()[0].is_barrier());
}

/// Las marcas de dirección que rodean a un autor no son parte de su nombre:
/// con ellas delante, detrás o a los dos lados es la misma persona, y con
/// solo ellas no es nadie.
#[test]
fn imp24_telegram_author_is_read_without_the_direction_marks_around_it() {
    let with_author = |author: &str| message("").replace("Iris", author);
    for author in [
        "\u{200e}Iris",
        "Iris\u{200f}",
        "\u{200e}Iris\u{200e}",
        "\u{2068}Iris\u{2069}",
    ] {
        let both = format!("{},{}", with_author(author), message(""));
        let mut session = telegram(&both).unwrap();
        assert_eq!(session.records()[0].label.as_deref(), Some("Iris"));
        // Es la misma participante que la que escribe sin marcas.
        let review = session.review_range(1, 2).unwrap();
        assert_eq!(review.rows()[0].alias, review.rows()[1].alias, "{author:?}");
    }
    let session = telegram(&with_author("\u{200e}\u{200f}")).unwrap();
    assert_eq!(session.records()[0].label, None);
}

/// Solo una fecha con la forma ISO del exportador llega a la cabecera y al
/// orden de fechas: cualquier otro texto del archivo se descarta.
#[test]
fn imp23_telegram_date_that_is_not_iso_never_reaches_the_header() {
    let dated = |date: &str| message("").replace("2026-12-21T09:15:00", date);
    for free in [
        "Texto libre del archivo",
        "21/12/2026 09:15",
        "",
        // Con la longitud de una fecha ISO, sin serlo.
        "2026-12-21 09:15:00",
        "2026/12/21T09:15:00",
        "2026-12-21T09.15.00",
        "2026-12-2AT09:15:00",
        // Una fecha ISO con algo más detrás, aunque sean cifras, o sin
        // terminar.
        "2026-12-21T09:15:00Z",
        "2026-12-21T09:15:001",
        "2026-12-21T09:15",
    ] {
        let two = format!("{},{}", dated(free), message(""));
        let session = telegram(&two).unwrap();
        assert_eq!(session.records()[0].header, "", "{free}");
        assert_eq!(session.records()[1].header, "2026-12-21T09:15:00");
        // Lo descartado tampoco cuenta como fecha anterior.
        assert!(session.records()[1].warnings.is_empty(), "{free}");
    }
}

#[test]
fn imp24_telegram_message_without_text_is_a_barrier() {
    let empty = message("").replace("Texto ficticio", "");
    assert!(telegram(&empty).unwrap().records()[0].is_barrier());
}

#[test]
fn imp24_telegram_keys_compatible_with_text_are_not_a_barrier() {
    // Claves compatibles con un mensaje de texto.
    let plain = message(
        r#","reply_to_message_id":1,"reactions":[{"type":"emoji","count":1,"emoji":"x","recent":[{"from":"Iris","from_id":"user1","date":"2026-12-21T09:15:00"}]}],"text_entities":[{"type":"plain","text":"Texto ficticio"}]"#,
    );
    assert!(!telegram(&plain).unwrap().records()[0].is_barrier());
}

/// Cada clave que acompaña a un mensaje de solo texto, ella sola, lo deja
/// como estaba: ni barrera ni aviso.
#[test]
fn imp24_telegram_each_key_compatible_with_text_alone_is_not_a_barrier() {
    for extra in [
        r#","date_unixtime":"1797844500""#,
        r#","text_entities":[{"type":"plain","text":"Texto ficticio"}]"#,
        r#","reply_to_message_id":1"#,
        r#","reply_to_peer_id":"channel1""#,
        r#","saved_from":"Canal ficticio""#,
        r#","author":"Firma ficticia""#,
        r#","via_bot":"bot_ficticio""#,
        r#","reactions":[]"#,
    ] {
        let session = telegram(&message(extra)).unwrap();
        assert!(!session.records()[0].is_barrier(), "{extra}");
        assert!(session.records()[0].warnings.is_empty(), "{extra}");
    }
    // El identificador del mensaje, que la muestra ya lleva, tampoco.
    assert!(message("").contains(r#""id":1"#));
    assert!(!telegram(&message("")).unwrap().records()[0].is_barrier());
}

/// Cada clave de edición o de reenvío, ella sola, avisa de lo suyo y el
/// mensaje sigue siendo de solo texto.
#[test]
fn imp24_telegram_each_edit_or_forward_key_alone_warns_without_a_barrier() {
    for (extra, warning) in [
        (r#","edited":"2026-12-21T09:16:00""#, Warning::Edited),
        (r#","edited_unixtime":"1797844560""#, Warning::Edited),
        (r#","forwarded_from":"Canal ficticio""#, Warning::Forwarded),
        (r#","forwarded_from_id":"channel1""#, Warning::Forwarded),
    ] {
        let session = telegram(&message(extra)).unwrap();
        assert_eq!(session.records()[0].warnings, [warning], "{extra}");
        assert!(!session.records()[0].is_barrier(), "{extra}");
    }
}

#[test]
fn imp24_telegram_invalid_json_is_rejected() {
    // JSON inválido, repetido, truncado o con otra forma: no se lee (`json`).
    // Un objeto sin mensajes no es un chat (`not_chat`) y un chat con la
    // lista vacía no tiene nada que importar (`empty`).
    for (bytes, reason) in [
        ("", "json"),
        ("[]", "json"),
        ("{}", "not_chat"),
        (r#"{"messages":{}}"#, "json"),
        (r#"{"messages":[]}"#, "empty"),
        (r#"{"messages":[1]}"#, "json"),
        (r#"{"messages":[{"type":"message","text":5}]}"#, "json"),
        (
            r#"{"messages":[{"type":"message","text":[{"type":"bold"}]}]}"#,
            "json",
        ),
        (
            r#"{"messages":[{"type":"message","type":"service"}]}"#,
            "json",
        ),
        (r#"{"messages":[],"messages":[]}"#, "json"),
        (r#"{"messages":[{"type":"message","text":"a"}]"#, "json"),
        (
            r#"{"messages":[{"type":"message","text":"a"}]} sobra"#,
            "json",
        ),
        ("21/12/26, 9:15 - Iris: Texto", "json"),
    ] {
        let read = || ImportSession::parse_telegram(bytes.as_bytes());
        assert_read_rejected(read, ImportError::Json, reason, bytes);
    }
}

#[test]
fn imp24_telegram_depth_is_bounded_before_parsing() {
    // Profundidad: se rechaza antes de analizar, aunque esté en una clave ignorada.
    let nested = |depth: usize| {
        message(&format!(
            r#","reactions":{}{}"#,
            "[".repeat(depth),
            "]".repeat(depth)
        ))
    };
    assert_eq!(telegram::MAX_DEPTH, 12);
    // Raíz, lista de mensajes y mensaje ya suman tres niveles.
    assert!(telegram(&nested(telegram::MAX_DEPTH - 3)).is_ok());
    let deep = nested(telegram::MAX_DEPTH - 2);
    assert_telegram_rejected(&deep, ImportError::Json, "depth");
}

/// Cada cierre baja un nivel y solo uno: lo que se abre después de cerrar
/// cuenta desde donde se estaba.
#[test]
fn imp24_telegram_depth_counts_one_level_for_each_closing_bracket() {
    let reopened = |depth: usize| {
        message(&format!(
            r#","reactions":{}[],[[]]{}"#,
            "[".repeat(depth - 2),
            "]".repeat(depth - 2)
        ))
    };
    // El mayor anidamiento es `depth`, alcanzado después de un cierre.
    assert!(telegram(&reopened(telegram::MAX_DEPTH - 3)).is_ok());
    let deep = reopened(telegram::MAX_DEPTH - 2);
    assert_telegram_rejected(&deep, ImportError::Json, "depth");
}

#[test]
fn imp24_telegram_brackets_inside_a_string_are_not_nesting() {
    // Los corchetes dentro de una cadena no cuentan como anidamiento.
    let quoted = message("").replace("Texto ficticio", &"[{".repeat(64));
    assert_eq!(
        telegram(&quoted).unwrap().records()[0].text,
        "[{".repeat(64)
    );
}

/// Una comilla escapada no cierra la cadena: los corchetes que la siguen
/// siguen siendo texto.
#[test]
fn imp24_telegram_brackets_after_an_escaped_quote_are_still_inside_the_string() {
    let text = format!(r#"\"{}"#, "[{".repeat(64));
    let quoted = message("").replace("Texto ficticio", &text);
    assert_eq!(
        telegram(&quoted).unwrap().records()[0].text,
        format!("\"{}", "[{".repeat(64))
    );
}

/// Una barra invertida escapada tampoco cierra la cadena: los corchetes que
/// la siguen siguen siendo texto.
#[test]
fn imp24_telegram_brackets_after_an_escaped_backslash_are_still_inside_the_string() {
    let text = format!(r"\\{}", "[{".repeat(64));
    let quoted = message("").replace("Texto ficticio", &text);
    assert_eq!(
        telegram(&quoted).unwrap().records()[0].text,
        format!("\\{}", "[{".repeat(64))
    );
}

/// El escape dura un carácter: la cadena que lo lleva se cierra donde se
/// cierra, y el anidamiento que viene detrás vuelve a contar.
#[test]
fn imp24_telegram_nesting_after_a_string_with_an_escape_still_counts() {
    let nested = |depth: usize| {
        message(&format!(
            r#","reactions":{}{}"#,
            "[".repeat(depth),
            "]".repeat(depth)
        ))
        .replace("Texto ficticio", r"Texto\\ficticio")
    };
    assert!(telegram(&nested(telegram::MAX_DEPTH - 3)).is_ok());
    let deep = nested(telegram::MAX_DEPTH - 2);
    assert_telegram_rejected(&deep, ImportError::Json, "depth");
}

/// Solo un TXT tiene líneas que citar: el JSON de Telegram numera mensajes.
#[test]
fn imp23_only_text_exports_cite_lines_of_the_file() {
    assert!(Profile::Android.cites_lines());
    assert!(Profile::Ios.cites_lines());
    assert!(!Profile::Telegram.cites_lines());
    assert!(!telegram(&message("")).unwrap().profile().cites_lines());
    assert!(
        parse("21/12/26, 9:15 - Iris: Texto")
            .profile()
            .cites_lines()
    );
}

#[test]
fn imp24_telegram_invalid_utf8_is_an_encoding_error() {
    let read = || ImportSession::parse_telegram(b"\xff");
    assert_read_rejected(read, ImportError::Encoding, "encoding", "byte suelto");
}

#[test]
fn imp24_telegram_control_characters_in_text_are_encoding_errors() {
    for escape in ["\\u0000", "\\r"] {
        let control = message("").replace("Texto ficticio", &format!("a{escape}b"));
        assert_telegram_rejected(&control, ImportError::Encoding, "control");
    }
}

#[test]
fn imp24_telegram_escaped_crlf_becomes_a_line_feed() {
    let crlf = message("").replace("Texto ficticio", "a\\r\\nb");
    assert_eq!(telegram(&crlf).unwrap().records()[0].text, "a\nb");
}

#[test]
fn imp24_telegram_input_of_the_limit_passes_and_one_more_byte_is_a_size_error() {
    let mut large = format!("\u{feff}{{\"messages\":[{}]}}", message("")).into_bytes();
    large.resize(INPUT_LIMIT, b' ');
    assert!(ImportSession::parse_telegram(&large).is_ok());
    large.push(b' ');
    assert!(matches!(
        ImportSession::parse_telegram(&large),
        Err(ImportError::Size)
    ));
}

#[test]
fn imp24_telegram_record_count_is_bounded() {
    // Recuento: 50 000 mensajes cargan y uno más se rechaza entero.
    let short = r#"{"type":"message","from":"I","text":"t"}"#;
    let many = |n: usize| vec![short; n].join(",");
    assert_eq!(telegram(&many(50_000)).unwrap().records().len(), 50_000);
    assert!(matches!(telegram(&many(50_001)), Err(ImportError::Count)));
    // Lo que pasa del límite no se guarda, pero el resto se lee hasta el final:
    // un archivo mayor se rechaza por lo mismo y no por quedar a medias.
    assert!(matches!(telegram(&many(50_003)), Err(ImportError::Count)));
}

/// Un mensaje con muchísimas claves distintas se lee en tiempo proporcional
/// a su tamaño: buscar las repetidas no puede costar el cuadrado. Con una
/// búsqueda lineal por clave esta prueba no termina en un tiempo razonable.
#[test]
fn imp24_telegram_message_with_very_many_keys_is_read_as_a_barrier() {
    let keys: String = (0..200_000)
        .map(|key| format!(r#","clave_{key}":1"#))
        .collect();
    let session = telegram(&message(&keys)).unwrap();
    assert!(session.records()[0].is_barrier());
}

/// La clave repetida se sigue rechazando aunque esté lejos de la primera.
#[test]
fn imp24_telegram_repeated_key_far_from_the_first_is_rejected() {
    let keys: String = (0..1_000)
        .map(|key| format!(r#","clave_{key}":1"#))
        .collect();
    let repeated = message(&format!(r#"{keys},"clave_0":2"#));
    assert_telegram_rejected(&repeated, ImportError::Json, "json");
}
