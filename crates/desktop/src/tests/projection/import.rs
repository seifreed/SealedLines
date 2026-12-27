//! Revisión de la importación: ayuda, líneas citadas y texto señalado.
use super::*;

/// Fallos de la importación, en el orden en que el núcleo los declara. Cada
/// uno se escribe una vez y de ahí salen la lista y un `match` sin comodín:
/// un fallo nuevo no compila hasta estar aquí, y entonces ya está en la lista.
fn import_errors() -> [ImportError; 11] {
    macro_rules! every {
        ($($variant:ident),+) => {{
            let all = [$(ImportError::$variant),+];
            for error in &all {
                match error {
                    $(ImportError::$variant)|+ => {}
                }
            }
            all
        }};
    }
    every!(
        Input,
        Size,
        Encoding,
        Header,
        Count,
        Range,
        Barrier,
        Participants,
        Review,
        DateOrder,
        Json
    )
}
fn import(reason: ImportReason) -> Help {
    Help::Import { reason }
}

/// La ayuda no cambia si el fallo llega envuelto por un caso de uso.
#[test]
fn projection_help_is_the_same_when_a_use_case_wraps_the_failure() {
    for error in import_errors() {
        let wrapped = Failure::from(sealedlines_app::AppError::Import(error));
        let direct = Failure::from(error);
        assert_eq!((wrapped.help, wrapped.code), (direct.help, direct.code));
    }
}

/// Tienen ayuda los fallos de leer el archivo, no los de revisar el tramo.
#[test]
fn projection_help_follows_the_import_read_failures() {
    let helped: Vec<_> = import_errors()
        .into_iter()
        .filter_map(|error| {
            let direct = Failure::from(error);
            direct.help.map(|help| (direct.code, help))
        })
        .collect();
    assert_eq!(
        helped,
        [
            ("IMP_INPUT", import(ImportReason::Input)),
            ("IMP_SIZE", import(ImportReason::Size)),
            ("IMP_ENCODING", import(ImportReason::Encoding)),
            ("IMP_HEADER", import(ImportReason::Header)),
            ("IMP_COUNT", import(ImportReason::Count)),
            ("IMP_JSON", import(ImportReason::Json)),
        ]
    );
}

/// Fuente que acaba de elegir un archivo ilegible. Devuelve la vista del fallo.
fn unreadable_import() -> (Desk, View) {
    let mut desk = Desk::memory();
    desk.unlock(DesktopMode::Source);
    let unreadable = desk.file("roto.txt");
    std::fs::write(&unreadable, b"\xff\xfe").unwrap();
    desk.offer(unreadable);
    let view = desk.attempt(pick_transcript());
    (desk, view)
}

#[test]
fn projection_help_accompanies_the_failed_import() {
    let (_desk, view) = unreadable_import();
    assert_eq!(view.help, Some(import(ImportReason::Encoding)));
}

/// La ayuda acompaña al fallo, no se queda en la pantalla.
#[test]
fn projection_help_does_not_stay_on_the_screen() {
    let (mut desk, _) = unreadable_import();
    assert_eq!(desk.run(Action::Status {}).help, None);
}

#[test]
fn projection_help_is_absent_for_a_refused_range() {
    let mut desk = Desk::unlocked(DesktopMode::Source);
    desk.import(".txt", &transcript(3));
    let view = desk.attempt(Action::PrepareRange(PrepareRange { start: 3, end: 9 }));
    assert_eq!((view.error_code, view.help), (Some("IMP_RANGE"), None));
}

/// Importa y devuelve las filas de la primera página de la revisión.
fn rows_of(desk: &mut Desk, suffix: &str, bytes: &[u8]) -> Vec<ReviewRow> {
    desk.import(suffix, bytes);
    let query = String::new();
    let Screen::Import { rows, .. } = desk
        .run(Action::ReviewPage(ReviewPage { page: 0, query }))
        .screen
    else {
        panic!("Revisión de la importación")
    };
    rows
}
/// Filas de un TXT de dos mensajes, el segundo con un carácter invisible.
fn rows_with_an_invisible_character() -> Vec<ReviewRow> {
    let mut desk = Desk::unlocked(DesktopMode::Source);
    let text = "21/12/26, 9:15 - Iris: Texto ficticio\n21/12/26, 9:16 - Iris: Con\u{200b}marca\n";
    rows_of(&mut desk, ".txt", text.as_bytes())
}

/// Lo que se ve de un texto ya partido, sin los códigos.
fn visible(segments: &[Segment]) -> String {
    segments
        .iter()
        .filter_map(|segment| match segment {
            Segment::Text(text) => Some(text.as_str()),
            Segment::Code(_) => None,
        })
        .collect()
}
/// Hay algún código entre los trozos.
fn coded(segments: &[Segment]) -> bool {
    segments
        .iter()
        .any(|segment| matches!(segment, Segment::Code(_)))
}

/// El código acompaña al aviso del núcleo: el registro sin aviso no lleva
/// ninguno y el que lo lleva enseña el suyo.
#[test]
fn projection_import_rows_flag_invisible_text() {
    let rows = rows_with_an_invisible_character();
    let flagged: Vec<_> = rows.iter().map(|row| coded(&row.text)).collect();
    assert_eq!(flagged, [false, true]);
    for row in &rows {
        assert_eq!(
            coded(&row.text),
            row.warnings.contains(&ImportWarning::Invisible)
        );
    }
}

/// Cabecera y etiqueta cruzan partidas como el cuerpo: una inversión de
/// dirección o un carácter de ancho cero llegan como su código, y el JSON que
/// recibe la interfaz no lleva el carácter ni su escape. El importador solo
/// admite U+200E y U+200F delante de la fecha, así que la cabecera lleva uno
/// de esos; la etiqueta admite cualquiera.
#[test]
fn projection_import_header_and_label_cross_with_codes_and_without_the_character() {
    let mut desk = Desk::unlocked(DesktopMode::Source);
    let chat = "\u{200e}21/12/26, 9:15 - Ir\u{202e}i\u{200b}s: Texto\u{200b}ficticio\n";
    let rows = rows_of(&mut desk, ".txt", chat.as_bytes());
    let [row] = &rows[..] else {
        panic!("Un registro")
    };
    let text = |text: &str| Segment::Text(text.into());
    let code = |code: &str| Segment::Code(code.into());
    assert_eq!(row.header, [code("U+200E"), text("21/12/26, 9:15 - ")]);
    assert_eq!(
        row.label,
        Some(vec![
            text("Ir"),
            code("U+202E"),
            text("i"),
            code("U+200B"),
            text("s")
        ])
    );
    assert_eq!(row.text, [text("Texto"), code("U+200B"), text("ficticio")]);
    let json = serde_json::to_string(row).unwrap();
    for (character, escape) in [
        ('\u{200b}', "\\u200b"),
        ('\u{200e}', "\\u200e"),
        ('\u{202e}', "\\u202e"),
    ] {
        assert!(!json.contains(character));
        assert!(!json.to_lowercase().contains(escape));
    }
    for code in ["U+200B", "U+200E", "U+202E"] {
        assert!(json.contains(code));
    }
}

#[test]
fn projection_import_rows_of_a_text_file_cite_their_lines() {
    let rows = rows_with_an_invisible_character();
    assert_eq!(rows[0].lines, Some((1, 1)));
    assert_eq!(rows[1].lines, Some((2, 2)));
}

#[test]
fn projection_import_rows_of_a_json_file_cite_no_lines() {
    let mut desk = Desk::unlocked(DesktopMode::Source);
    let telegram = include_bytes!("../../../../../examples/telegram/result.json");
    let rows = rows_of(&mut desk, ".json", telegram);
    assert!(!rows.is_empty() && rows.iter().all(|row| row.lines.is_none()));
}

#[test]
fn projection_row_text_names_its_invisible_characters() {
    let mut desk = Desk::unlocked(DesktopMode::Source);
    let chat = "21/12/26, 9:15 - Iris: Texto ficticio\n\
                21/12/26, 9:16 - Iris: Con\u{200b}marca y\u{202e}otra\u{feff}\n";
    let Screen::Import { rows, .. } = desk.import(".txt", chat.as_bytes()).screen else {
        panic!("Revisión de la importación")
    };
    let [plain, flagged] = &rows[..] else {
        panic!("Dos registros")
    };
    assert_eq!(plain.text, [Segment::Text("Texto ficticio".into())]);
    let text = |text: &str| Segment::Text(text.into());
    let code = |code: &str| Segment::Code(code.into());
    assert_eq!(
        flagged.text,
        [
            text("Con"),
            code("U+200B"),
            text("marca y"),
            code("U+202E"),
            text("otra"),
            code("U+FEFF")
        ]
    );
    // Lo señalado es el mismo texto del archivo: nada más y nada menos.
    assert_eq!(visible(&flagged.text), "Conmarca yotra");
}

/// El texto de una fila se acota en bytes, como el límite del dominio, sin
/// partir un carácter: una letra de dos bytes no duplica lo que se enseña.
#[test]
fn projection_review_text_is_bounded_in_bytes_at_a_character_boundary() {
    let limit = sealedlines_protocol::TEXT_LIMIT;
    let mut desk = Desk::unlocked(DesktopMode::Source);
    let long = "ñ".repeat(limit);
    let view = desk.import(
        ".txt",
        format!("21/12/26, 9:15 - Persona ficticia: {long}\n").as_bytes(),
    );
    let Screen::Import { rows, .. } = view.screen else {
        panic!("La importación debe enseñar la revisión")
    };
    assert!(rows[0].truncated);
    let shown = visible(&rows[0].text);
    assert_eq!(shown.len(), limit - limit % 2);
    assert!(long.starts_with(&shown));
}

/// Cada fila de la revisión lleva el número de su registro, desde 1, y solo
/// dice que su texto está cortado cuando lo está.
#[test]
fn review_rows_are_numbered_from_one_and_say_when_their_text_is_cut() {
    let long = "a".repeat(sealedlines_protocol::TEXT_LIMIT + 1);
    let exact = "b".repeat(sealedlines_protocol::TEXT_LIMIT);
    let transcript = format!(
        "21/12/26, 9:15 - Persona ficticia: corto\n\
         21/12/26, 9:16 - Persona ficticia: {exact}\n\
         21/12/26, 9:17 - Persona ficticia: {long}\n"
    );
    let mut desk = Desk::unlocked(DesktopMode::Source);
    let Screen::Import { rows, .. } = desk.import(".txt", transcript.as_bytes()).screen else {
        panic!("Revisión de la importación")
    };
    let shown: Vec<(usize, bool)> = rows.iter().map(|row| (row.record, row.truncated)).collect();
    assert_eq!(shown, [(1, false), (2, false), (3, true)]);
}
