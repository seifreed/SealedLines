//! Exportaciones de WhatsApp: los dos perfiles, varias líneas, orden físico y
//! una muestra por formato.
use super::*;

/// Las tres entradas de referencia de cada perfil, ya revisadas.
fn reference_review(bytes: &[u8]) -> (ImportSession, RangeReview) {
    let mut session = ImportSession::parse(bytes).unwrap();
    let review = session.review_range(2, 4).unwrap();
    (session, review)
}

#[test]
fn imp01_both_profiles_read_the_reference_rows_with_stable_aliases() {
    for bytes in [ANDROID, IOS] {
        let (_, review) = reference_review(bytes);
        assert_eq!(review.rows()[0].alias, "A");
        assert_eq!(review.rows()[1].text, "Voy a denunciar el vertido.");
        assert_eq!(review.rows()[2].alias, "B");
    }
}

#[test]
fn imp01_both_profiles_accept_the_three_reviewed_rows() {
    for bytes in [ANDROID, IOS] {
        let (session, review) = reference_review(bytes);
        let rows = session
            .accept(&review, crate::test_support::ALL_CONFIRMED)
            .unwrap();
        assert_eq!(rows.len(), 3);
    }
}

#[test]
fn imp01_line_endings_bom_and_final_newline_do_not_change_the_records() {
    let text = std::str::from_utf8(ANDROID).unwrap().trim_end_matches('\n');
    for text in [
        text.to_owned(),
        format!("\u{feff}{text}\n"),
        text.replace('\n', "\r\n"),
    ] {
        assert_eq!(parse(&text).records().len(), 4);
    }
}

#[test]
fn imp02_last_message_alone_gets_the_first_alias() {
    for bytes in [ANDROID, IOS] {
        let mut session = ImportSession::parse(bytes).unwrap();
        assert_eq!(session.review_range(4, 4).unwrap().rows()[0].alias, "A");
    }
}

#[test]
fn imp03_multiline_body_keeps_blank_lines_spaces_and_warns() {
    let mut session = ImportSession::parse(include_bytes!(
        "../../../../../examples/whatsapp/multilinea.txt"
    ))
    .unwrap();
    let rows = session.review_range(1, 2).unwrap();
    assert_eq!(rows.rows()[0].text, "Parte: uno\n\n  fin ");
    assert!(rows.warnings().contains(&Warning::Continuation));
}

#[test]
fn imp04_identical_and_earlier_messages_stay_in_physical_order_with_a_warning() {
    let session = parse(
        "21/12/26, 9:15 - Iris: Igual\n21/12/26, 9:15 - Iris: Igual\n21/12/26, 8:00 - Álex: Antes\n",
    );
    // El orden es el del archivo: ni se agrupan los iguales ni se adelanta
    // el que lleva una hora anterior.
    let read: Vec<_> = session
        .records
        .iter()
        .map(|record| (record.label.as_deref(), record.text.as_str()))
        .collect();
    assert_eq!(
        read,
        [
            (Some("Iris"), "Igual"),
            (Some("Iris"), "Igual"),
            (Some("Álex"), "Antes")
        ]
    );
    let backwards: Vec<_> = session
        .records
        .iter()
        .map(|record| record.warnings.contains(&Warning::ClockBackwards))
        .collect();
    assert_eq!(backwards, [false, false, true]);
}

#[test]
fn imp19_each_export_format_matches_its_expected_contract() {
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

/// Respalda el único `expect` del importador: las tres expresiones de
/// cabecera embebidas compilan.
#[test]
fn embedded_grammar_compiles() {
    assert!(whatsapp::Grammar::compile().is_ok());
}
