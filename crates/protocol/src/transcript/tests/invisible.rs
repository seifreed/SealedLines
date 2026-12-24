//! Caracteres invisibles: el aviso del importador y el texto señalado.
use super::*;
use crate::shown::{Fragment, fragments};

/// Extremos de cada rango de caracteres invisibles y sus vecinos de fuera.
const EDGES: [char; 25] = [
    '\u{200a}',
    '\u{200b}',
    '\u{200f}',
    '\u{2010}',
    '\u{2027}',
    '\u{2028}',
    '\u{202e}',
    '\u{202f}',
    '\u{205f}',
    '\u{2060}',
    '\u{2069}',
    '\u{206a}',
    '\u{fefe}',
    '\u{feff}',
    '\u{ff00}',
    'a',
    ' ',
    '\u{00ad}',
    '\u{3164}',
    '\u{fe0d}',
    '\u{fe0e}',
    '\u{fe0f}',
    '\u{e0001}',
    '\u{e0041}',
    '\u{e0fff}',
];

/// Mensaje con el carácter en medio del cuerpo.
fn session_with(character: char) -> ImportSession {
    let body = format!("antes{character}después");
    parse(&format!("21/12/26, 9:15 - Iris: {body}\n"))
}

/// El aviso del importador y el texto señalado salen de la misma definición
/// de «carácter invisible»: en cada extremo de cada rango, y en sus vecinos
/// de fuera, o están los dos o no está ninguno.
#[test]
fn invisible_warning_and_marked_fragments_share_one_definition() {
    for character in EDGES {
        let session = session_with(character);
        let record = &session.records()[0];
        let warned = record.warnings.contains(&Warning::Invisible);
        let marked = fragments(&record.text);
        let pointed = marked.contains(&Fragment::Invisible(character));
        assert_eq!(warned, pointed, "U+{:04X}", u32::from(character));
        assert_eq!(warned, marked.len() == 3, "U+{:04X}", u32::from(character));
    }
}

#[test]
fn marked_fragments_joined_again_are_the_original_text() {
    for character in EDGES {
        let session = session_with(character);
        let record = &session.records()[0];
        let marked = fragments(&record.text);
        // Unidos de nuevo, los trozos son el texto original.
        let joined: String = marked
            .into_iter()
            .map(|fragment| match fragment {
                Fragment::Visible(text) => text,
                Fragment::Invisible(invisible) => invisible.to_string(),
            })
            .collect();
        assert_eq!(joined, record.text);
    }
}

#[test]
fn empty_text_has_no_fragments() {
    assert!(fragments("").is_empty());
}

#[test]
fn consecutive_invisible_characters_are_marked_one_by_one() {
    assert_eq!(
        fragments("\u{200e}\u{200f}"),
        [
            Fragment::Invisible('\u{200e}'),
            Fragment::Invisible('\u{200f}')
        ]
    );
}
