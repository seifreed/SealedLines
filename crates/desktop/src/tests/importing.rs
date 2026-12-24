//! Importación por el camino de la persona: el archivo que elige, lo que el
//! núcleo detecta en él y lo que pregunta antes de revisar.
use super::*;

/// Fuente con el archivo sin prueba del orden de fecha recién importado.
fn ambiguous_import() -> (Desk, View) {
    let mut desk = Desk::unlocked(DesktopMode::Source);
    desk.offer(desk.write(
        "ambigua.txt",
        include_bytes!("../../../../examples/whatsapp/fecha-ambigua.txt"),
    ));
    let view = desk.run(pick_transcript());
    (desk, view)
}

/// Archivo sin prueba del orden de fecha: se pregunta antes de revisar.
#[test]
fn imp_desktop_ambiguous_date_is_asked_on_import() {
    let (_desk, view) = ambiguous_import();
    assert!(matches!(
        view.screen,
        Screen::Import {
            profile: Profile::Android,
            date_order: None,
            date_by_person: false,
            date_question: Some((3, 4)),
            ..
        }
    ));
    assert_eq!(view.error_code, None);
}
#[test]
fn imp_desktop_ambiguous_date_unanswered_refuses_the_range() {
    let (mut desk, _) = ambiguous_import();
    let view = desk.attempt(Action::PrepareRange(PrepareRange { start: 2, end: 4 }));
    assert_eq!(view.error_code, Some("IMP_DATE_ORDER"));
    assert_eq!(view.error, Some(Refusal::ImportDateOrder));
    assert!(matches!(view.screen, Screen::Import { .. }));
}
#[test]
fn imp_desktop_ambiguous_date_answer_is_recorded_as_the_persons() {
    let (mut desk, _) = ambiguous_import();
    let view = desk.run(Action::SetDateOrder(SetDateOrder { day_first: false }));
    assert!(matches!(
        view.screen,
        Screen::Import {
            date_order: Some(DateOrder::MonthDay),
            date_by_person: true,
            date_question: Some((3, 4)),
            ..
        }
    ));
}
#[test]
fn imp_desktop_ambiguous_date_answered_warns_in_the_range_review() {
    let (mut desk, _) = ambiguous_import();
    desk.run(Action::SetDateOrder(SetDateOrder { day_first: false }));
    let view = desk.run(Action::PrepareRange(PrepareRange { start: 2, end: 4 }));
    let Screen::Range { warnings, .. } = view.screen else {
        panic!("Revisión del tramo")
    };
    assert!(warnings.contains(&ImportWarning::AmbiguousDate));
}

/// Archivos que no son una conversación, con el código de su rechazo.
fn unrecognised() -> [(&'static str, &'static [u8], &'static str); 4] {
    [
        (
            "compra.txt",
            include_bytes!("../../../../examples/whatsapp/no-reconocido.txt").as_slice(),
            "IMP_HEADER",
        ),
        ("roto.txt", b"\xff\xfe".as_slice(), "IMP_ENCODING"),
        ("chat.zip", b"PK".as_slice(), "IMP_INPUT"),
        (
            "cuenta.json",
            include_bytes!("../../../../examples/telegram/cuenta-completa.json").as_slice(),
            "IMP_JSON",
        ),
    ]
}

/// Archivo no reconocido: código estable y un motivo que no lo repite.
#[test]
fn imp_desktop_unrecognised_files_have_stable_codes() {
    let mut desk = Desk::unlocked(DesktopMode::Source);
    for (name, bytes, code) in unrecognised() {
        desk.offer(desk.write(name, bytes));
        let view = desk.attempt(pick_transcript());
        assert_eq!(view.error_code, Some(code), "{name}");
        // El motivo es una clave para el catálogo: ni el código ni el nombre
        // del archivo viajan en él.
        let refusal = serde_json::to_string(&view.error.unwrap()).unwrap();
        assert!(
            !refusal.contains("IMP_") && !refusal.contains(name),
            "{name}"
        );
    }
}
#[test]
fn imp_desktop_unrecognised_files_save_nothing() {
    let mut desk = Desk::unlocked(DesktopMode::Source);
    for (name, bytes, _) in unrecognised() {
        desk.offer(desk.write(name, bytes));
        desk.attempt(pick_transcript());
    }
    let Screen::Cases { cases, .. } = desk.run(Action::List(List { page: 0 })).screen else {
        panic!("Lista de expedientes")
    };
    assert!(cases.is_empty());
}

/// Fuente con la exportación de Telegram recién importada.
fn telegram_import() -> (Desk, View) {
    let mut desk = Desk::unlocked(DesktopMode::Source);
    desk.offer(desk.write(
        "result.JSON",
        include_bytes!("../../../../examples/telegram/result.json"),
    ));
    let view = desk.run(pick_transcript());
    (desk, view)
}

/// Telegram se detecta por el archivo elegido, sin preguntar la fuente.
#[test]
fn imp_desktop_telegram_is_detected_from_the_file() {
    let (_desk, view) = telegram_import();
    let Screen::Import {
        profile,
        date_order,
        date_question,
        total,
        rows,
        ..
    } = view.screen
    else {
        panic!("Revisión de la importación")
    };
    assert_eq!(
        (profile, date_order, date_question, total),
        (Profile::Telegram, Some(DateOrder::YearFirst), None, 9)
    );
    assert!(rows[0].barrier && rows[4].barrier && !rows[1].barrier);
    assert!(rows[5].warnings.contains(&ImportWarning::Edited));
    assert!(rows[6].warnings.contains(&ImportWarning::Forwarded));
}
#[test]
fn imp_desktop_telegram_range_is_reviewed_like_any_other() {
    let (mut desk, _) = telegram_import();
    let view = desk.run(Action::PrepareRange(PrepareRange { start: 2, end: 4 }));
    let Screen::Range { lines, .. } = view.screen else {
        panic!("Revisión del tramo")
    };
    assert_eq!(lines.len(), 3);
}
