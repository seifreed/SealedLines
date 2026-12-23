//! Exportaciones de WhatsApp: perfiles, cabeceras, varias líneas y marcadores.
use super::*;

#[test]
fn imp01_imp02_profiles_and_single_last_message() {
    for bytes in [ANDROID, IOS] {
        let mut session = ImportSession::parse(bytes).unwrap();
        let review = session.review_range(2, 4).unwrap();
        assert_eq!(review.rows()[0].alias, "A");
        assert_eq!(review.rows()[1].text, "Voy a denunciar el vertido.");
        assert_eq!(review.rows()[2].alias, "B");
        assert_eq!(session.review_range(4, 4).unwrap().rows()[0].alias, "A");
        let review = session.review_range(2, 4).unwrap();
        let rows = session.accept(&review, Confirmations::ALL).unwrap();
        assert_eq!(rows.len(), 3);
    }
    let text = std::str::from_utf8(ANDROID).unwrap().trim_end_matches('\n');
    for text in [
        text.to_owned(),
        format!("\u{feff}{text}\n"),
        text.replace('\n', "\r\n"),
    ] {
        assert_eq!(parse(&text).records.len(), 4);
    }
}

#[test]
fn imp03_imp04_multiline_and_physical_order() {
    let mut session = ImportSession::parse(include_bytes!(
        "../../../../../examples/whatsapp/multilinea.txt"
    ))
    .unwrap();
    let rows = session.review_range(1, 2).unwrap();
    assert_eq!(rows.rows()[0].text, "Parte: uno\n\n  fin ");
    assert!(rows.warnings().contains(&Warning::Continuation));
    let session = parse(
        "21/12/26, 9:15 - Iris: Igual\n21/12/26, 9:15 - Iris: Igual\n21/12/26, 8:00 - Álex: Antes\n",
    );
    assert_eq!(session.records.len(), 3);
    assert!(
        session.records[2]
            .warnings
            .contains(&Warning::ClockBackwards)
    );
}

#[test]
fn imp05_imp06_dates_encoding_and_nul() {
    // Sin un campo mayor que 12 el archivo no demuestra el orden: se pregunta.
    let mut session = parse("3/4/26, 9:15 - Iris: Texto");
    assert_eq!(session.date_order(), None);
    assert_eq!(session.date_question(), Some((3, 4)));
    assert!(matches!(
        session.review_range(1, 1),
        Err(ImportError::DateOrder)
    ));
    session.set_date_order(DateOrder::DayMonth).unwrap();
    assert_eq!(session.date_order(), Some(DateOrder::DayMonth));
    assert!(
        session.records[0]
            .warnings
            .contains(&Warning::AmbiguousDate)
    );
    assert!(session.review_range(1, 1).is_ok());
    assert!(matches!(
        ImportSession::parse(b"29/2/25, 9:15 - Iris: Texto"),
        Err(ImportError::Header)
    ));
    for bytes in [b"\xff".as_slice(), b"\0", b"Texto\r"] {
        assert!(matches!(
            ImportSession::parse(bytes),
            Err(ImportError::Encoding)
        ));
    }
    assert_eq!(parse("29/2/2000, 0:00 - Iris: Texto").records.len(), 1);
    assert!(matches!(
        ImportSession::parse(b"29/2/1900, 9:15 - Iris: Texto"),
        Err(ImportError::Header)
    ));
}

#[test]
fn imp13_dubious_headers_fail_closed() {
    assert!(matches!(
        ImportSession::parse(include_bytes!(
            "../../../../../examples/whatsapp/mezcla.txt"
        )),
        Err(ImportError::Header)
    ));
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
fn imp19_real_export_formats_by_platform_and_locale() {
    let expected: serde_json::Value = serde_json::from_slice(include_bytes!(
        "../../../../../examples/whatsapp/esperado-formatos.json"
    ))
    .unwrap();
    let samples = sample!(
        "whatsapp",
        "android-es-12h.txt",
        "android-en-us.txt",
        "android-de.txt",
        "android-pt-br.txt",
        "android-guiones.txt",
        "android-es-marcas.txt",
        "ios-en-us.txt",
        "ios-ca.txt",
        "ios-de.txt",
        "ios-iso.txt",
        "ios-es-marcas.txt",
        "fecha-ambigua.txt",
        "fecha-contradictoria.txt",
        "no-reconocido.txt",
        "hora-12h-invalida.txt",
        "periodo-del-dia.txt",
        "separadores-mezclados.txt",
        "reloj-mezclado.txt",
    );
    assert_eq!(samples.len(), expected.as_object().unwrap().len());
    for (name, bytes) in samples {
        let contract = &expected[name];
        match ImportSession::parse(bytes) {
            Err(error) => assert_eq!(error.code(), contract["error"], "{name}"),
            Ok(session) => check_contract(name, session, contract),
        }
    }
}

fn header_variants_reach_the_same_message() {
    // Cada cabecera lleva al mismo mensaje; la hora de la tarde ordena bien.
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

fn meridiem_orders_midnight_and_noon() {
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

fn unsupported_header_shapes_are_rejected() {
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

#[test]
fn imp20_header_variants_meridiem_spaces_and_direction_marks() {
    header_variants_reach_the_same_message();
    meridiem_orders_midnight_and_noon();
    unsupported_header_shapes_are_rejected();
}

fn markers_by_language_are_barriers() {
    for body in [
        "<Multimedia omitido>",
        "<Media omitted>",
        "<Fitxers multimèdia omesos>",
        "<Medien ausgeschlossen>",
        "<Médias omis>",
        "<Media omessi>",
        "<Mídia oculta>",
        "<Ficheiro não revelado>",
        "\u{200e}imagen omitida",
        "\u{200e}Video omitido",
        "\u{200e}GIF omitido",
        "\u{200e}image omitted",
        "\u{200e}Imatge omesa",
        "\u{200e}Bild weggelassen",
        "\u{200e}image absente",
        "\u{200e}immagine omessa",
        "\u{200e}imagem ocultada",
        "\u{200e}<adjunto: 00000001-PHOTO-2026-12-21-09-15-00.jpg>",
        "\u{200e}<attached: 00000001-PHOTO-2026-12-21-09-15-00.jpg>",
        "\u{200e}<adjunt: 00000001-PHOTO-2026-12-21-09-15-00.jpg>",
        "IMG-20261221-WA0001.jpg (archivo adjunto)",
        "IMG-20261221-WA0001.jpg (file attached)",
        "\u{200e}IMG-20261221-WA0001.jpg (Datei angehängt)",
        "Se eliminó este mensaje.",
        "Eliminaste este mensaje.",
        "This message was deleted",
        "You deleted this message.",
        "Aquest missatge s'ha eliminat",
        "Diese Nachricht wurde gelöscht.",
        "ubicación: https://maps.google.com/?q=0.0,0.0",
        "<Se omitió el mensaje de voz de reproducción única.>",
        "  ",
    ] {
        let mut session = parse(&format!("21/12/26, 9:15 - Iris: {body}"));
        assert!(session.records()[0].is_barrier(), "{body}");
        assert!(matches!(
            session.review_range(1, 1),
            Err(ImportError::Barrier)
        ));
    }
}

fn plain_text_resembling_a_marker_is_not_a_barrier() {
    // Texto corriente que se parece a un marcador: no es barrera.
    for body in [
        "La imagen omitida era la del cartel.",
        "ubicación: te la paso luego",
        "Dijo que se eliminó este mensaje. Y otro.",
        "<Multimedia omitido> y algo más",
    ] {
        assert!(
            !parse(&format!("21/12/26, 9:15 - Iris: {body}")).records()[0].is_barrier(),
            "{body}"
        );
    }
}

fn edited_marks_keep_the_body_and_warn() {
    // Editado: el cuerpo se conserva literal, con su marca, y se avisa.
    for body in [
        "Texto ficticio <Se editó este mensaje.>",
        "Texto ficticio \u{200e}<Se editó este mensaje.>",
        "Texto ficticio <This message was edited>",
        "Texto ficticio <Aquest missatge s'ha editat>",
        "Uno\ndos <Se editó este mensaje.>",
    ] {
        let mut session = parse(&format!("[21/12/26, 9:15:00] Iris: {body}"));
        let review = session.review_range(1, 1).unwrap();
        assert_eq!(review.rows()[0].text, body);
        assert!(review.warnings().contains(&Warning::Edited), "{body}");
    }
    assert!(
        !parse("21/12/26, 9:15 - Iris: Se editó este mensaje ayer").records()[0]
            .warnings
            .contains(&Warning::Edited)
    );
}

fn application_notices_and_direction_marks() {
    // En iOS un cuerpo que empieza por U+200E lo escribió la aplicación.
    let ios = parse("[21/12/26, 9:15:00] Grupo ficticio: \u{200e}Iris creó el grupo.");
    assert!(ios.records()[0].is_barrier());
    // En Android esa marca solo produce un aviso; el evento va sin autor.
    let android = parse(
        "21/12/26, 9:15 - Iris: \u{200e}Texto\n21/12/26, 9:16 - Iris creó el grupo \"Ficticio\"",
    );
    assert!(!android.records()[0].is_barrier());
    assert!(android.records()[0].warnings.contains(&Warning::Invisible));
    assert!(android.records()[1].is_barrier());
    // Las marcas de dirección alrededor de un teléfono no crean otro alias.
    let mut session = parse(
        "21/12/26, 9:15 - \u{202a}+34 600 000 000\u{202c}: Uno\n21/12/26, 9:16 - +34 600 000 000: Dos",
    );
    let review = session.review_range(1, 2).unwrap();
    assert_eq!(review.rows()[1].alias, "A");
}

#[test]
fn imp22_markers_by_language_deleted_edited_and_ios_notices() {
    markers_by_language_are_barriers();
    plain_text_resembling_a_marker_is_not_a_barrier();
    edited_marks_keep_the_body_and_warn();
    application_notices_and_direction_marks();
}

/// Respalda el único `expect` del importador: las tres expresiones de
/// cabecera embebidas compilan.
#[test]
fn embedded_grammar_compiles() {
    assert!(whatsapp::Grammar::compile().is_ok());
}
