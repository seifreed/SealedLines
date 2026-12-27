//! Lo que queda a la vista de quien recibe y lo que viaja.
use super::*;

/// La fuente lo ve todo; lo que dice que ve quien recibe tiene un hueco por
/// cada posición sin autorizar y otro por cada posición de relleno.
#[test]
fn projection_source_lines_are_whole_and_recipient_lines_have_the_holes() {
    let (mut desk, accepted) = Desk::with_accepted_grant();
    let source = desk.open(DesktopMode::Source, &accepted);
    assert!(
        source
            .lines
            .iter()
            .all(|line| matches!(line, Line::Revealed { .. }))
    );
    assert_eq!(revealed(&source.recipient), source.authorized);
    assert_eq!(
        revealed(&source.lines),
        [accepted.first, accepted.requested, accepted.delivered]
    );
    assert_eq!(source.recipient.len(), 16);
}

/// Es, línea a línea, lo que el lector tiene tras verificar las entregas.
#[test]
fn projection_recipient_lines_are_what_the_viewer_ends_up_reading() {
    let (mut desk, accepted) = Desk::with_accepted_grant();
    let source = desk.open(DesktopMode::Source, &accepted);
    let viewer = desk.open(DesktopMode::Viewer, &accepted);
    let json = |lines: &[Line]| serde_json::to_string(lines).unwrap();
    assert_eq!(json(&source.recipient), json(&viewer.lines));
    assert!(viewer.recipient.is_empty());
}

/// Texto de un archivo de intercambio con todo lo que lleva codificado en
/// base64url ya decodificado, capa a capa.
fn unwrapped(document: &str) -> String {
    use base64::{Engine, prelude::BASE64_URL_SAFE_NO_PAD};
    let mut layers = vec![document.to_owned()];
    for _ in 0..3 {
        let last = layers.last().cloned().unwrap_or_default();
        let decoded: String = last
            .split(|character: char| {
                !(character.is_ascii_alphanumeric() || "-_".contains(character))
            })
            .filter_map(|token| BASE64_URL_SAFE_NO_PAD.decode(token).ok())
            .filter_map(|bytes| String::from_utf8(bytes).ok())
            .collect::<Vec<_>>()
            .join("\n");
        layers.push(decoded);
    }
    layers.join("\n")
}

/// Ni la entrega inicial ni la ampliación llevan lo que la conversación
/// original tenía en sus cabeceras, se mire en la capa que se mire.
#[test]
fn projection_deliveries_carry_nothing_from_the_original_headers() {
    let (desk, _) = Desk::with_grant();
    let chat = include_str!("../../../../../examples/whatsapp/android.txt");
    let (date, name) = ("21/12/26", "Iris");
    assert!(chat.contains(date) && chat.contains(name));
    for file in ["initial.slines", "grant.slines"] {
        let delivered = unwrapped(&std::fs::read_to_string(desk.file(file)).unwrap());
        assert!(
            !delivered.contains(date) && !delivered.contains(name),
            "{file}"
        );
    }
}

/// Sí llevan el texto que la fuente decidió compartir.
#[test]
fn projection_deliveries_carry_the_text_the_source_shared() {
    let (_desk, granted) = Desk::with_grant();
    let delivered = unwrapped(&std::fs::read_to_string(&granted.file).unwrap());
    assert!(delivered.contains("Voy a denunciar"));
}

/// El informe de exposición de la fuente solo cuenta mensajes: de la
/// cabecera no hay nada que contar, y la interfaz lo dice en su texto.
#[test]
fn projection_exposure_of_the_source_counts_only_messages() {
    let (mut desk, granted) = Desk::with_grant();
    desk.open(DesktopMode::Source, &granted);
    desk.run(Action::ShareAgain {});
    let Screen::Preview { preview } = desk
        .run(Action::PreviewInitial(PreviewInitial {
            label: "Otro destino ficticio".into(),
            slots: vec![2, 3],
        }))
        .screen
    else {
        panic!("Vista de consentimiento")
    };
    let exposure = preview.exposure.unwrap();
    assert_eq!((exposure.total, exposure.shared), (3, 2));
}

#[test]
fn exposure_counts_cumulative_positions_without_anonymity_score() {
    for (total, shared, expected) in [
        (256, 3, 9883),
        (3, 1, 6667),
        // El redondeo es al más cercano: 14,2857… % sube a 14,29 %.
        (7, 6, 1429),
        (8, 7, 1250),
        (1, 1, 0),
        (1, 0, 10_000),
        (0, 0, 0),
    ] {
        let lines: Vec<Line> = (1..=total)
            .map(|position| {
                if position <= shared {
                    Line::Revealed {
                        position,
                        alias: Segment::split("A"),
                        text: Segment::split("Ficticio"),
                    }
                } else {
                    Line::Private { position }
                }
            })
            .collect();
        let report = Exposure::from_lines(&lines);
        assert_eq!(report.total, usize::from(total));
        assert_eq!(report.shared, usize::from(shared));
        assert_eq!(report.private, usize::from(total - shared));
        assert_eq!(report.private_hundredths, expected);
    }
}

/// Una línea revelada cruza a la interfaz con sus caracteres invisibles o de
/// dirección nombrados por su código: ni el alias ni el texto llevan el
/// carácter, así que la interfaz no puede pintarlo ni dejar que se copie.
#[test]
fn projection_revealed_line_names_its_invisible_characters() -> Result<(), serde_json::Error> {
    let line = Line::from(sealedlines_protocol::VisibleLine::Revealed {
        position: 1,
        alias: "B\u{200b}".into(),
        text: "abc\u{202e}dcba".into(),
    });
    assert!(matches!(line, Line::Revealed { .. }));
    let Line::Revealed { alias, text, .. } = &line else {
        return Ok(());
    };
    assert_eq!(
        alias,
        &[Segment::Text("B".into()), Segment::Code("U+200B".into())]
    );
    assert_eq!(
        text,
        &[
            Segment::Text("abc".into()),
            Segment::Code("U+202E".into()),
            Segment::Text("dcba".into())
        ]
    );
    let written = serde_json::to_string(&line)?;
    assert!(!written.contains(['\u{202e}', '\u{200b}']));
    assert!(!written.contains("\\u202e") && !written.contains("\\u200b"));
    Ok(())
}
