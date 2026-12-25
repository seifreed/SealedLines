//! Cabeceras de WhatsApp: variantes admitidas, formas dudosas y fechas que no existen.
use super::*;

#[test]
fn imp05_leap_day_is_a_header_error_outside_leap_years() {
    assert!(matches!(
        ImportSession::parse(b"29/2/25, 9:15 - Iris: Texto"),
        Err(ImportError::Header)
    ));
    assert_eq!(parse("29/2/2000, 0:00 - Iris: Texto").records.len(), 1);
    assert!(matches!(
        ImportSession::parse(b"29/2/1900, 9:15 - Iris: Texto"),
        Err(ImportError::Header)
    ));
}

#[test]
fn imp13_mixed_profiles_are_a_header_error() {
    assert!(matches!(
        ImportSession::parse(include_bytes!(
            "../../../../../examples/whatsapp/mezcla.txt"
        )),
        Err(ImportError::Header)
    ));
}

#[test]
fn imp13_dubious_line_start_is_rejected_instead_of_joining_the_previous_body() {
    for line in [
        "29/2/25, 9:15 - Iris: Texto",
        "21-12-26 9:15 texto",
        "21/12/26, 25:00 - Iris: Texto",
        "[21/12/2026, 09:15:00] Iris: Otro",
    ] {
        assert!(matches!(
            ImportSession::parse(format!("{}{}", lines(1), line).as_bytes()),
            Err(ImportError::Header)
        ));
    }
}

#[test]
fn imp20_header_variants_reach_the_same_message() {
    // Cada cabecera lleva al mismo mensaje.
    for header in [
        "21/12/26, 9:15 - ",
        "21/12/2026, 09:15 - ",
        "21/12/26 9:15 - ",
        "21.12.2026, 09:15 - ",
        "21-12-2026 09:15 - ",
        "2026-12-21, 09:15 - ",
        "2026/12/21, 9:15 - ",
        "12/21/26, 9:15 AM - ",
        "12/21/26, 9:15\u{202f}AM - ",
        "12/21/26, 9:15\u{a0}am - ",
        "21/12/26, 9:15 a. m. - ",
        "21/12/26, 9:15\u{202f}a.\u{202f}m. - ",
        "21/12/26, 9:15 a.\u{a0}m. - ",
        "21/12/26, 9:15 a.m. - ",
        "\u{200e}21/12/26, 9:15 - ",
        "[21/12/26, 9:15:00] ",
        "[21/12/26 9:15:00] ",
        "\u{200e}[21/12/26, 9:15:00\u{202f}AM] ",
        "\u{200f}[21.12.26, 09:15:00] ",
        "[2026-12-21, 09:15:00] ",
    ] {
        let mut session = parse(&format!("{header}\u{200e}Iris\u{200e}: Texto ficticio"));
        assert!(session.date_order().is_some(), "{header}");
        let record = &session.records()[0];
        assert_eq!(record.label.as_deref(), Some("Iris"), "{header}");
        assert_eq!(record.text, "Texto ficticio", "{header}");
        assert_eq!(record.header, header);
        assert!(record.warnings.contains(&Warning::Invisible));
        assert_eq!(session.review_range(1, 1).unwrap().rows()[0].alias, "A");
    }
}

#[test]
fn imp20_meridiem_orders_midnight_and_noon() {
    // 12 a. m. es medianoche y 12 p. m. mediodía: no hay retroceso.
    let session = parse(
        "12/21/26, 12:05 AM - Iris: Uno\n12/21/26, 11:59 AM - Iris: Dos\n12/21/26, 12:01 PM - Iris: Tres\n12/21/26, 1:00 PM - Iris: Cuatro\n12/21/26, 9:00 AM - Iris: Cinco",
    );
    let backwards: Vec<_> = session
        .records()
        .iter()
        .map(|r| r.warnings.contains(&Warning::ClockBackwards))
        .collect();
    assert_eq!(backwards, [false, false, false, false, true]);
    assert_eq!(session.date_order(), Some(DateOrder::MonthDay));
}

#[test]
fn imp20_unsupported_header_shapes_are_rejected_after_a_valid_line() {
    // Formas no admitidas: se rechazan, nunca se adjuntan al mensaje previo.
    for line in [
        "21/12/26, 0:15 AM - Iris: Texto",
        "21/12/26, 13:15 p. m. - Iris: Texto",
        "21/12/26, 9:60 - Iris: Texto",
        "21/12/026, 9:15 - Iris: Texto",
        "121/12/26, 9:15 - Iris: Texto",
        "21.12/26, 9:15 - Iris: Texto",
        "21.12.26, 9:15 nachm. - Iris: Texto",
        "21/12/26, 9:15 PM - Iris: Texto",
        "21.12.26, 9:15 - Iris: Texto",
        "2026-12-21, 9:15 - Iris: Texto",
        "[21/12/26, 9:15:00] Iris: Texto",
        "31/4/26, 9:15 - Iris: Texto",
        "12/21/26, 9:15 - Iris: Texto",
    ] {
        assert!(
            matches!(
                ImportSession::parse(format!("{}{}", lines(1), line).as_bytes()),
                Err(ImportError::Header)
            ),
            "{line}"
        );
    }
}

/// La coma tras la fecha es parte de la forma que fija la primera cabecera:
/// una línea que la pone o la quita no es otra cabecera del mismo archivo.
#[test]
fn imp20_header_that_adds_or_drops_the_comma_is_rejected() {
    for (first, second) in [
        ("21/12/26, 9:15", "21/12/26 9:16"),
        ("21/12/26 9:15", "21/12/26, 9:16"),
    ] {
        let text = format!("{first} - Iris: Uno\n{second} - Iris: Dos");
        assert!(
            matches!(
                ImportSession::parse(text.as_bytes()),
                Err(ImportError::Header)
            ),
            "{second}"
        );
        let same = format!("{first} - Iris: Uno\n{first} - Iris: Dos");
        assert_eq!(parse(&same).records().len(), 2, "{first}");
    }
}

/// Un día o un mes tienen una o dos cifras: con tres, aunque el número
/// exista, la línea no es una cabecera.
#[test]
fn imp20_day_or_month_of_three_digits_is_not_a_header() {
    for header in ["021/12/26, 9:15", "2026-12-021, 9:15"] {
        assert!(
            matches!(
                ImportSession::parse(format!("{header} - Iris: Texto").as_bytes()),
                Err(ImportError::Header)
            ),
            "{header}"
        );
    }
}

/// La hora de un reloj de doce horas va de la una a las doce, y la de uno de
/// veinticuatro no pasa de las 23:59:59: la primera cabecera del archivo, que
/// no tiene con qué compararse, se rechaza por la hora misma.
#[test]
fn imp20_hour_outside_its_clock_is_rejected_in_the_first_header() {
    for header in [
        "21/12/26, 0:15 AM",
        "21/12/26, 13:15 PM",
        "21/12/26, 24:00",
        "21/12/26, 9:60",
    ] {
        assert!(
            matches!(
                ImportSession::parse(format!("{header} - Iris: Texto").as_bytes()),
                Err(ImportError::Header)
            ),
            "{header}"
        );
    }
    for header in ["21/12/26, 1:15 AM", "21/12/26, 12:15 PM", "21/12/26, 23:59"] {
        assert!(
            ImportSession::parse(format!("{header} - Iris: Texto").as_bytes()).is_ok(),
            "{header}"
        );
    }
}

#[test]
fn imp20_year_first_and_month_first_dates_are_validated_alone() {
    // Sin el otro archivo delante, año primero valida mes y día.
    assert!(matches!(
        ImportSession::parse(b"2026-13-01, 9:15 - Iris: Texto"),
        Err(ImportError::Header)
    ));
    assert!(matches!(
        ImportSession::parse(b"2/30/26, 9:15 - Iris: Texto"),
        Err(ImportError::Header)
    ));
}

/// Una etiqueta hecha solo de espacios o de marcas de dirección no nombra a
/// nadie: la línea es un evento, sin autor.
#[test]
fn imp02_label_of_only_blanks_or_direction_marks_is_no_author() {
    for label in ["\u{200e}", " ", "\u{200e} \u{200f}", "\u{2068}\u{2069}"] {
        let session = parse(&format!("21/12/26, 9:15 - {label}: Texto ficticio"));
        assert_eq!(session.records()[0].label, None, "{label:?}");
    }
    let session = parse("21/12/26, 9:15 - \u{200e}I\u{200e}: Texto ficticio");
    assert_eq!(session.records()[0].label.as_deref(), Some("I"));
}

/// El calendario no tiene día cero ni año cero, y cada mes acaba en su
/// último día: se comprueba en la propia regla, sin contar con que la
/// lectura de la cabecera ya descartó los campos a cero.
#[test]
fn imp05_calendar_has_no_day_zero_no_year_zero_and_no_day_past_the_month() {
    use crate::transcript::calendar::valid_date;
    assert!(valid_date(1, 1, 1));
    assert!(!valid_date(0, 1, 2026));
    assert!(!valid_date(1, 1, 0));
    assert!(!valid_date(1, 0, 2026));
    assert!(!valid_date(1, 13, 2026));
    for (month, last) in [(1, 31), (2, 28), (4, 30), (12, 31)] {
        assert!(valid_date(last, month, 2026), "{month}");
        assert!(!valid_date(last + 1, month, 2026), "{month}");
    }
    // Bisiestos: cada cuatro años, salvo los siglos que no son múltiplo de 400.
    assert!(valid_date(29, 2, 2028));
    assert!(!valid_date(29, 2, 2100));
    assert!(valid_date(29, 2, 2000));
}

/// Cada registro cita las líneas del archivo que ocupa, contadas desde 1:
/// la de su cabecera y la última de su texto.
#[test]
fn imp02_records_cite_the_lines_of_the_file_they_span() {
    let session = parse(
        "21/12/26, 9:15 - Iris: Uno\nsigue en otra línea\ny en otra\n21/12/26, 9:16 - Bruno: Dos",
    );
    let lines: Vec<_> = session
        .records()
        .iter()
        .map(|record| (record.first_line, record.last_line))
        .collect();
    assert_eq!(lines, [(1, 3), (4, 4)]);
}

/// La hora llega hasta las 23:59:59, estas incluidas; un minuto o un
/// segundo 60, o cualquier valor mayor, no son una hora.
#[test]
fn imp05_time_runs_up_to_the_last_second_of_the_day() {
    for header in [
        "21/12/26, 23:59 - ",
        "[21/12/26, 23:59:59] ",
        "[21/12/26, 0:00:00] ",
    ] {
        let session = parse(&format!("{header}Iris: Texto ficticio"));
        assert_eq!(session.records().len(), 1, "{header}");
    }
    for header in [
        "21/12/26, 24:00 - ",
        "21/12/26, 9:60 - ",
        "21/12/26, 9:61 - ",
        "[21/12/26, 9:15:60] ",
        "[21/12/26, 9:15:61] ",
    ] {
        assert!(
            matches!(
                ImportSession::parse(format!("{header}Iris: Texto ficticio").as_bytes()),
                Err(ImportError::Header)
            ),
            "{header}"
        );
    }
}

/// Variantes menos frecuentes que la gramática admite: el día de una cifra
/// con el año delante, el espacio duro o estrecho entre la fecha y la hora, y
/// el indicador a. m./p. m. en mayúsculas con puntos o pegado a la hora.
#[test]
fn imp20_less_common_header_variants_are_read() {
    for header in [
        "2026-12-1, 9:15 - ",
        "21/12/26,\u{a0}9:15 - ",
        "21/12/26\u{202f}9:15 - ",
        "21/12/26, 9:15 A. M. - ",
        "12/21/26, 9:15AM - ",
    ] {
        let session = parse(&format!("{header}Iris: Texto ficticio"));
        let record = &session.records()[0];
        assert_eq!(record.header, header);
        assert_eq!(record.label.as_deref(), Some("Iris"), "{header}");
        assert_eq!(record.text, "Texto ficticio", "{header}");
    }
}

/// Un mes, una hora, unos minutos o unos segundos con una cifra de más o de
/// menos no son una cabecera, aunque el número que forman exista.
#[test]
fn imp20_field_with_a_digit_too_many_or_too_few_is_not_a_header() {
    for line in [
        "21/012/26, 9:15 - Iris: Texto",
        "21/12/26, 009:15 - Iris: Texto",
        "21/12/26, 9:5 - Iris: Texto",
        "21/12/26, 9:015 - Iris: Texto",
        "[21/12/26, 9:15:5] Iris: Texto",
        "[21/12/26, 9:15:005] Iris: Texto",
    ] {
        assert!(
            matches!(
                ImportSession::parse(line.as_bytes()),
                Err(ImportError::Header)
            ),
            "{line}"
        );
    }
}

/// Una cabecera sin nada detrás abre un registro vacío y sin autor, que es
/// barrera: no se rechaza el archivo ni se pega al mensaje anterior.
#[test]
fn imp02_header_with_nothing_after_it_is_an_empty_record() {
    for (first, bare) in [
        ("21/12/26, 9:15 - Iris: Uno", "21/12/26, 9:16 - "),
        ("[21/12/26, 9:15:00] Iris: Uno", "[21/12/26, 9:16:00] "),
    ] {
        let session = parse(&format!("{first}\n{bare}"));
        let [message, empty] = session.records() else {
            panic!("dos registros: {bare}");
        };
        assert_eq!(message.text, "Uno");
        assert_eq!(empty.header, bare);
        assert_eq!((empty.label.as_deref(), empty.text.as_str()), (None, ""));
        assert!(empty.is_barrier());
    }
}
