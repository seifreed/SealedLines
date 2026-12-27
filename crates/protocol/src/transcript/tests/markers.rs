//! Marcadores de WhatsApp: multimedia, eliminados, editados y avisos de la aplicación.
use super::*;

#[test]
fn imp22_markers_by_language_are_barriers() {
    for body in [
        "<Multimedia omitido>",
        "<Media omitted>",
        "<Fitxers multimèdia omesos>",
        "<Medien ausgeschlossen>",
        "<Médias omis>",
        "<Media omessi>",
        "<Mídia oculta>",
        "<Ficheiro não revelado>",
        // Con espacios alrededor sigue siendo el marcador.
        " <Media omitted>  ",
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

#[test]
fn imp22_plain_text_resembling_a_marker_is_not_a_barrier() {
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

#[test]
fn imp22_edited_marks_keep_the_body_and_warn() {
    // Editado: el cuerpo se conserva literal, con su marca, y se avisa.
    for body in [
        "Texto ficticio <Se editó este mensaje.>",
        "Texto ficticio \u{200e}<Se editó este mensaje.>",
        "Texto ficticio <This message was edited>",
        "Texto ficticio <Aquest missatge s'ha editat>",
        "Uno\ndos <Se editó este mensaje.>",
        // Con espacios detrás de la marca.
        "Texto ficticio <This message was edited>  ",
    ] {
        let mut session = parse(&format!("[21/12/26, 9:15:00] Iris: {body}"));
        let review = session.review_range(1, 1).unwrap();
        assert_eq!(review.rows()[0].text, body);
        assert!(review.warnings().contains(&Warning::Edited), "{body}");
    }
}

#[test]
fn imp22_text_mentioning_an_edit_is_not_marked_as_edited() {
    // La marca cierra la línea: ni el texto que la menciona ni la marca
    // seguida de un punto lo son.
    for body in [
        "Se editó este mensaje ayer",
        "Texto ficticio <Se editó este mensaje>.",
    ] {
        assert!(
            !parse(&format!("21/12/26, 9:15 - Iris: {body}")).records()[0]
                .warnings
                .contains(&Warning::Edited),
            "{body}"
        );
    }
}

#[test]
fn imp22_ios_body_starting_with_a_direction_mark_is_an_application_notice() {
    // En iOS un cuerpo que empieza por U+200E lo escribió la aplicación.
    let ios = parse("[21/12/26, 9:15:00] Grupo ficticio: \u{200e}Iris creó el grupo.");
    assert!(ios.records()[0].is_barrier());
}

#[test]
fn imp22_android_direction_mark_only_warns_and_authorless_event_is_a_barrier() {
    // En Android esa marca solo produce un aviso; el evento va sin autor.
    let android = parse(
        "21/12/26, 9:15 - Iris: \u{200e}Texto\n21/12/26, 9:16 - Iris creó el grupo \"Ficticio\"",
    );
    assert!(!android.records()[0].is_barrier());
    assert!(android.records()[0].warnings.contains(&Warning::Invisible));
    assert!(android.records()[1].is_barrier());
}

#[test]
fn imp22_direction_marks_around_a_phone_do_not_create_another_alias() {
    // Las marcas de dirección alrededor de un teléfono no crean otro alias.
    let mut session = parse(
        "21/12/26, 9:15 - \u{202a}+34 600 000 000\u{202c}: Uno\n21/12/26, 9:16 - +34 600 000 000: Dos",
    );
    let review = session.review_range(1, 2).unwrap();
    assert_eq!(review.rows()[1].alias, "A");
}

/// La marca de derecha a izquierda en un extremo, como la de izquierda a
/// derecha, no forma parte del marcador ni de la marca de mensaje editado.
#[test]
fn imp22_right_to_left_mark_at_an_edge_does_not_hide_a_marker() {
    for body in ["\u{200f}<Media omitted>", "<Media omitted>\u{200f}"] {
        let session = parse(&format!("21/12/26, 9:15 - Iris: {body}"));
        assert!(session.records()[0].is_barrier(), "{body:?}");
    }
    let session = parse("21/12/26, 9:15 - Iris: Texto <This message was edited>\u{200f}");
    assert!(session.records()[0].warnings.contains(&Warning::Edited));
    assert!(!session.records()[0].is_barrier());
}

/// El marcador se busca en la primera línea del cuerpo, tenga las que tenga
/// detrás.
#[test]
fn imp22_marker_on_the_first_line_is_a_barrier_however_many_follow() {
    let text = "21/12/26, 9:15 - Iris: <Multimedia omitido>\nsegunda\ntercera";
    assert!(parse(text).records()[0].is_barrier());
    let text = "21/12/26, 9:15 - Iris: primera\nsegunda\n<Multimedia omitido>";
    assert!(!parse(text).records()[0].is_barrier());
}
