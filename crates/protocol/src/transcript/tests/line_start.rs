//! Principio de línea: una cabecera solo abre un mensaje si empieza la línea,
//! y lo que empieza como una fecha sin ser una cabecera se rechaza.
use super::*;

/// Primera línea de un archivo de cada perfil.
const FIRST_LINES: [&str; 2] = [
    "21/12/26, 9:15 - Iris: Uno",
    "[21/12/26, 9:15:00] Iris: Uno",
];

/// Lo que da leer `line` detrás de un primer mensaje de cada perfil.
fn after_a_message(line: &str) -> Vec<Result<ImportSession, ImportError>> {
    FIRST_LINES
        .iter()
        .map(|first| ImportSession::parse(format!("{first}\n{line}").as_bytes()))
        .collect()
}

/// Una línea que cita una cabecera, de Android o de iOS, a mitad de frase
/// sigue siendo texto del mensaje anterior: no abre un mensaje de otra
/// persona ni cambia el perfil del archivo.
#[test]
fn imp02_header_quoted_inside_a_line_is_not_another_message() {
    for quoted in [
        "me dijo: 21/12/26, 9:00 - Bruno: inventado",
        "me dijo: [21/12/26, 9:00:00] Bruno: inventado",
        "me dijo: \u{200e}21/12/26, 9:00 - Bruno: inventado",
        "me dijo: \u{200e}[21/12/26, 9:00:00] Bruno: inventado",
    ] {
        for session in after_a_message(quoted) {
            let session = session.unwrap();
            let [record] = session.records() else {
                panic!("un solo registro: {quoted}");
            };
            assert_eq!(record.label.as_deref(), Some("Iris"), "{quoted}");
            assert_eq!(record.text, format!("Uno\n{quoted}"));
            assert_eq!((record.first_line, record.last_line), (1, 2));
        }
    }
}

/// Una línea que empieza como una fecha con su hora, entre corchetes o sin
/// ellos y con marcas de dirección delante o sin ellas, y no es una cabecera
/// completa, se rechaza: no se pega al mensaje anterior.
#[test]
fn imp13_line_starting_like_a_date_that_is_no_header_is_rejected() {
    for line in [
        "[21/12/26 9:15 texto",
        "\u{200e}[21/12/26 9:15 texto",
        "\u{200f}[21/12/26 9:15 texto",
        "\u{200e}\u{200f}[21/12/26 9:15 texto",
        "\u{200e}21/12/26 9:15 texto",
        "\u{200f}\u{200e}21/12/26 9:15 texto",
        "21.12.26 9:15 texto",
        "21-12-26 9:15 texto",
        "1/2/6 9:15 texto",
        "2026/1226/2026 0915: texto",
        "21/12/26,9:15 texto",
        "21/12/26,  9:15 texto",
        "21/12/26\u{a0}9:15 texto",
        "21/12/26\u{202f}9:15 texto",
    ] {
        for result in after_a_message(line) {
            assert!(matches!(result, Err(ImportError::Header)), "{line:?}");
        }
    }
}

/// Lo que solo se parece a una fecha, o la cita a mitad de frase, es texto:
/// continúa el mensaje anterior y no se rechaza de más.
#[test]
fn imp13_line_that_only_resembles_a_date_continues_the_message() {
    for line in [
        "quedamos el [21/12/26 9:15 en la plaza",
        "nota: 21-12-26 9:15 texto",
        "20261/12/26 9:15 texto",
        "21/12345/26 9:15 texto",
        "21/12/26123 9:15 texto",
        "21/12/26 12345: texto",
        "21/12/26 9 15 texto",
        "21/12/26 texto 9:15",
        "21_12_26 9:15 texto",
        "[[21/12/26 9:15 texto",
        "\u{200e}\u{200e}\u{200e}[21/12/26 9:15 texto",
    ] {
        for session in after_a_message(line) {
            let session = session.unwrap();
            assert_eq!(session.records().len(), 1, "{line:?}");
            assert_eq!(session.records()[0].text, format!("Uno\n{line}"));
        }
    }
}

/// Delante de una cabecera caben hasta dos marcas de dirección. Con tres la
/// línea ya no es una cabecera: continúa el mensaje anterior, con su aviso
/// de caracteres invisibles, en lugar de abrir otro.
#[test]
fn imp20_header_admits_up_to_two_direction_marks_before_it() {
    for (first, header) in [
        ("21/12/26, 9:15 - Iris: Uno", "21/12/26, 9:16 - Bruno: Dos"),
        (
            "[21/12/26, 9:15:00] Iris: Uno",
            "[21/12/26, 9:16:00] Bruno: Dos",
        ),
    ] {
        for marks in [
            "\u{200e}",
            "\u{200f}",
            "\u{200e}\u{200f}",
            "\u{200f}\u{200f}",
        ] {
            let session = parse(&format!("{first}\n{marks}{header}"));
            assert_eq!(session.records().len(), 2, "{marks:?}{header}");
            assert_eq!(session.records()[1].label.as_deref(), Some("Bruno"));
        }
        let three = format!("\u{200e}\u{200f}\u{200e}{header}");
        let session = parse(&format!("{first}\n{three}"));
        let [record] = session.records() else {
            panic!("un solo registro: {header}");
        };
        assert_eq!(record.text, format!("Uno\n{three}"));
        assert!(record.warnings.contains(&Warning::Invisible));
    }
}

/// Lo que da cada línea de la tabla detrás de un primer mensaje: `true` si
/// se rechaza por su cabecera, `false` si continúa el mensaje anterior.
fn assert_not_a_header(cases: &[(&str, bool)]) {
    for (line, rejected) in cases {
        for result in after_a_message(line) {
            if *rejected {
                assert!(matches!(result, Err(ImportError::Header)), "{line:?}");
                continue;
            }
            let session = result.unwrap();
            let [record] = session.records() else {
                panic!("un solo registro: {line:?}");
            };
            assert_eq!(record.text, format!("Uno\n{line}"));
        }
    }
}

/// Cada campo de la fecha y de la hora es de cifras, y no puede faltar. Con
/// una letra en su sitio, o vacío, la línea no es una cabecera: no abre un
/// mensaje ni detiene la lectura con un error de fecha. Es texto mientras no
/// llegue a parecer una fecha con su hora; desde ahí se rechaza.
#[test]
fn imp20_date_or_time_field_that_is_not_made_of_digits_is_not_a_header() {
    assert_not_a_header(&[
        ("ab/12/26, 9:15 - Bruno: no", false),
        ("21/ab/26, 9:15 - Bruno: no", false),
        ("21/12/ab, 9:15 - Bruno: no", false),
        ("21/12/26, x:15 - Bruno: no", false),
        ("/12/26, 9:15 - Bruno: no", false),
        ("21//26, 9:15 - Bruno: no", false),
        ("21/12/, 9:15 - Bruno: no", false),
        ("21/12/26, :15 - Bruno: no", false),
        ("2026/12/, 9:15 - Bruno: no", false),
        ("21/12/26, 9:xx - Bruno: no", true),
        ("21/12/26, 9:15:xx - Bruno: no", true),
        ("[ab/12/26, 9:15:00] Bruno: no", false),
        ("[21/12/26, x:15:00] Bruno: no", false),
        ("[/12/26, 9:15:00] Bruno: no", false),
        ("[21/12/26, :15:00] Bruno: no", false),
    ]);
}

/// Los separadores de la fecha, el espacio que la separa de la hora y las
/// letras del indicador a. m./p. m. son los que son: otro carácter en su
/// sitio no da una cabecera.
#[test]
fn imp20_separator_or_meridiem_letter_of_another_kind_is_not_a_header() {
    assert_not_a_header(&[
        ("21x12/26, 9:15 - Bruno: no", false),
        ("21/12x26, 9:15 - Bruno: no", false),
        ("21x12x26, 9:15 - Bruno: no", false),
        ("21/12/26,x9:15 - Bruno: no", false),
        ("21/12/26x9:15 - Bruno: no", false),
        ("[21x12/26, 9:15:00] Bruno: no", false),
    ]);
}

/// Delante de una cabecera solo caben marcas de dirección: con otro texto
/// pegado a ella, la línea es texto del mensaje anterior.
#[test]
fn imp02_header_with_other_characters_stuck_before_it_is_not_a_header() {
    assert_not_a_header(&[
        ("ab[21/12/26, 9:15:00] Bruno: no", false),
        ("ab21/12/26, 9:15 - Bruno: no", false),
        ("x[21/12/26, 9:15:00] Bruno: no", false),
        ("x21/12/26, 9:15 - Bruno: no", false),
    ]);
}

/// Con un primer mensaje que ya lleva indicador a. m./p. m., una línea cuyo
/// indicador tiene otra letra u otro carácter por espacio no es otra cabecera
/// de esa forma: empieza como una fecha con su hora y se rechaza.
#[test]
fn imp20_meridiem_written_with_other_characters_is_rejected_among_meridiem_headers() {
    let first = "21/12/26, 9:15 p. m. - Iris: Uno";
    assert_eq!(parse(first).records().len(), 1);
    for line in [
        "21/12/26, 9:16xp. m. - Bruno: no",
        "21/12/26, 9:16 p.xm. - Bruno: no",
        "21/12/26, 9:16 x. m. - Bruno: no",
        "21/12/26, 9:16 xm - Bruno: no",
        "21/12/26, 9:16 px - Bruno: no",
        "21/12/26, 9:16 p. x. - Bruno: no",
    ] {
        let result = ImportSession::parse(format!("{first}\n{line}").as_bytes());
        assert!(matches!(result, Err(ImportError::Header)), "{line:?}");
    }
}

/// Minutos o segundos que no son cifras no llegan a leerse como una fecha:
/// el rechazo es el de la cabecera, y así consta.
#[test]
fn log_minutes_or_seconds_that_are_not_digits_are_rejected_as_a_header_not_as_a_date() {
    for line in [
        "21/12/26, 9:xx - Bruno: no",
        "21/12/26, 9:15:xx - Bruno: no",
    ] {
        let bytes = format!("{}\n{line}", FIRST_LINES[0]);
        let (result, events) = capture(|| ImportSession::parse(bytes.as_bytes()));
        assert!(matches!(result, Err(ImportError::Header)), "{line:?}");
        assert_eq!(events.len(), 1, "{line:?}");
        let event = named(&events, "import.rejected")[0];
        assert_eq!(event["reason"], "header", "{line:?}");
    }
}
