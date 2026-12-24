//! Revisión de la importación: ayuda, líneas citadas y texto señalado.
use super::*;

/// Fallos de la importación, en el orden en que el núcleo los declara.
const IMPORT_ERRORS: [ImportError; 11] = [
    ImportError::Input,
    ImportError::Size,
    ImportError::Encoding,
    ImportError::Header,
    ImportError::Count,
    ImportError::Range,
    ImportError::Barrier,
    ImportError::Participants,
    ImportError::Review,
    ImportError::DateOrder,
    ImportError::Json,
];
fn import(reason: ImportReason) -> Help {
    Help::Import { reason }
}

/// La ayuda no cambia si el fallo llega envuelto por un caso de uso.
#[test]
fn projection_help_is_the_same_when_a_use_case_wraps_the_failure() {
    for error in IMPORT_ERRORS {
        let wrapped = Failure::from(sealedlines_app::AppError::Import(error));
        let direct = Failure::from(error);
        assert_eq!((wrapped.help, wrapped.code), (direct.help, direct.code));
    }
}

/// Tienen ayuda los fallos de leer el archivo, no los de revisar el tramo.
#[test]
fn projection_help_follows_the_import_read_failures() {
    let helped: Vec<_> = IMPORT_ERRORS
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

#[test]
fn projection_import_rows_flag_invisible_text() {
    let rows = rows_with_an_invisible_character();
    let flagged: Vec<_> = rows.iter().map(|row| row.marked.is_some()).collect();
    assert_eq!(flagged, [false, true]);
    for row in &rows {
        assert_eq!(
            row.marked.is_some(),
            row.warnings.contains(&ImportWarning::Invisible)
        );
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
fn projection_marked_text_is_the_row_text_with_its_invisible_characters_named() {
    let mut desk = Desk::unlocked(DesktopMode::Source);
    let chat = "21/12/26, 9:15 - Iris: Texto ficticio\n\
                21/12/26, 9:16 - Iris: Con\u{200b}marca y\u{202e}otra\u{feff}\n";
    let Screen::Import { rows, .. } = desk.import(".txt", chat.as_bytes()).screen else {
        panic!("Revisión de la importación")
    };
    let [plain, flagged] = &rows[..] else {
        panic!("Dos registros")
    };
    assert_eq!(plain.marked, None);
    let segments = flagged.marked.clone().unwrap();
    let text = |text: &str| Segment::Text(text.into());
    let code = |code: &str| Segment::Code(code.into());
    assert_eq!(
        segments,
        [
            text("Con"),
            code("U+200B"),
            text("marca y"),
            code("U+202E"),
            text("otra"),
            code("U+FEFF")
        ]
    );
    // Lo señalado es el mismo texto que se enseña: nada más y nada menos.
    let visible: String = segments
        .iter()
        .filter_map(|segment| match segment {
            Segment::Text(text) => Some(text.as_str()),
            Segment::Code(_) => None,
        })
        .collect();
    assert_eq!(visible, "Conmarca yotra");
    assert_eq!(flagged.text, "Con\u{200b}marca y\u{202e}otra\u{feff}");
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
    assert_eq!(rows[0].text.len(), limit - limit % 2);
    assert!(long.starts_with(&rows[0].text));
}
