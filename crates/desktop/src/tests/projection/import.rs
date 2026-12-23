//! Revisión de la importación: ayuda, líneas citadas y texto señalado.
use super::*;

#[test]
fn projection_help_follows_the_import_read_failures() {
    let helped: Vec<_> = [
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
    ]
    .into_iter()
    .filter_map(|error| {
        // La ayuda no cambia si el fallo llega envuelto por un caso de uso.
        let wrapped = Failure::from(sealedlines_app::AppError::Import(error));
        let direct = Failure::from(error);
        assert_eq!((wrapped.help, wrapped.code), (direct.help, direct.code));
        direct.help.map(|help| (direct.code, help))
    })
    .collect();
    let import = |reason| Help::Import { reason };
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
    let mut desk = Desk::memory();
    desk.unlock(DesktopMode::Source);
    let unreadable = desk.file("roto.txt");
    std::fs::write(&unreadable, b"\xff\xfe").unwrap();
    desk.offer(unreadable);
    let view = desk.attempt(Action::Import {});
    assert_eq!(view.help, Some(import(ImportReason::Encoding)));
    // La ayuda acompaña al fallo, no se queda en la pantalla.
    assert_eq!(desk.run(Action::Status {}).help, None);
    desk.import(".txt", &transcript(3));
    let view = desk.attempt(Action::PrepareRange(PrepareRange { start: 3, end: 9 }));
    assert_eq!((view.error_code, view.help), (Some("IMP_RANGE"), None));
}

#[test]
fn projection_import_rows_cite_lines_and_flag_invisible_text() {
    let mut desk = Desk::memory();
    desk.unlock(DesktopMode::Source);
    let rows_of = |desk: &mut Desk, suffix: &str, bytes: &[u8]| {
        desk.import(suffix, bytes);
        let query = String::new();
        let Screen::Import { rows, .. } = desk
            .run(Action::ReviewPage(ReviewPage { page: 0, query }))
            .screen
        else {
            panic!("Revisión de la importación")
        };
        rows
    };
    let text = "21/12/26, 9:15 - Iris: Texto ficticio\n21/12/26, 9:16 - Iris: Con\u{200b}marca\n";
    let rows = rows_of(&mut desk, ".txt", text.as_bytes());
    let flagged: Vec<_> = rows.iter().map(|row| row.marked.is_some()).collect();
    assert_eq!(flagged, [false, true]);
    assert_eq!(rows[0].lines, Some((1, 1)));
    assert_eq!(rows[1].lines, Some((2, 2)));
    for row in &rows {
        assert_eq!(
            row.marked.is_some(),
            row.warnings.contains(&ImportWarning::Invisible)
        );
    }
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
