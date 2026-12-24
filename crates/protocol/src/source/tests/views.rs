//! Lo que la fuente enseña de su tramo y de su recibo: el tramo es solo de
//! mensajes; el recibo incluye el relleno, que nunca queda a la vista.
use super::*;

/// Posición y texto a la vista de cada línea; `None` si es un hueco.
fn seen(lines: &[VisibleLine]) -> Vec<(u16, Option<&str>)> {
    lines
        .iter()
        .map(|line| match line {
            VisibleLine::Revealed { position, text, .. } => (*position, Some(text.as_str())),
            VisibleLine::Private { position } => (*position, None),
        })
        .collect()
}

const FIRST: &str = "MARCADOR_SINTETICO_001";
const SECOND: &str = "MARCADOR_SINTETICO_002";
const THIRD: &str = "MARCADOR_SINTETICO_003";

#[test]
fn source_sees_its_whole_span_with_alias_and_text() {
    let source = source(3);
    let own = source.own_lines();
    assert_eq!(
        seen(&own),
        [(1, Some(FIRST)), (2, Some(SECOND)), (3, Some(THIRD))]
    );
    assert!(matches!(&own[0], VisibleLine::Revealed { alias, .. } if alias == "A"));
}

/// El tramo y el recibo con solo unas posiciones a la vista, y el recibo
/// como lo tiene quien lo recibió: con lo autorizado hasta ahora.
#[test]
fn source_shows_its_span_and_its_receipt_with_only_what_is_asked() {
    let (source, _, _) = delivered(3, &[3]);
    assert_eq!(
        seen(&source.span_with(&[2])),
        [(1, None), (2, Some(SECOND)), (3, None)]
    );
    assert_eq!(
        seen(&source.receipt_with(&[1])),
        [(1, Some(FIRST)), (2, None), (3, None)]
    );
    assert_eq!(
        seen(&source.recipient_lines()),
        [(1, None), (2, None), (3, Some(THIRD))]
    );
}

/// En la v2 el tramo sigue siendo solo de mensajes, con la posición que
/// cada uno ocupa en el recibo; el recibo trae además el relleno, que no se
/// enseña aunque se pida.
#[test]
fn padded_source_keeps_filler_out_of_its_span_and_private_in_its_receipt() {
    let mut source = source_v2(3, Some(2));
    assert_eq!(
        seen(&source.own_lines()),
        [
            (3, Some(FIRST)),
            (4, Some(SECOND)),
            (5, Some("MENSAJE_REVELADO_SINTETICO"))
        ]
    );
    assert_eq!(
        seen(&source.span_with(&[1, 4])),
        [(3, None), (4, Some(SECOND)), (5, None)]
    );
    let receipt = source.receipt_with(&[1, 4, 16]);
    assert_eq!(receipt.len(), 16);
    let shown: Vec<_> = seen(&receipt)
        .into_iter()
        .filter(|(_, text)| text.is_some())
        .collect();
    assert_eq!(shown, [(4, Some(SECOND))]);
    let preview = source.preview_initial_now(&[5]).unwrap();
    source.decide_now(preview, APPROVE).unwrap();
    let recipient = source.recipient_lines();
    assert_eq!(recipient.len(), 16);
    assert_eq!(seen(&recipient)[4], (5, Some("MENSAJE_REVELADO_SINTETICO")));
    assert_eq!(
        seen(&recipient)
            .iter()
            .filter(|(_, text)| text.is_some())
            .count(),
        1
    );
}

/// La biblioteca de SD-JWT pregunta al firmante su algoritmo: el del perfil.
#[test]
fn signer_declares_the_algorithm_of_the_profile() {
    assert_eq!(source(1).signer.algorithm(), "ES256");
}
