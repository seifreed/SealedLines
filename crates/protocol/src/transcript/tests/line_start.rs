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
