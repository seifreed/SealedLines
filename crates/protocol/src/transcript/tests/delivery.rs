//! De la conversación importada a dos entregas verificadas.
use super::*;
use crate::test_support::TestEntropy;

/// Importa tres mensajes, entrega la posición 3 y amplía con la 2. Devuelve
/// lo que ve quien recibe.
fn viewer_after_two_deliveries() -> ViewerCase {
    let text = "21/12/26, 9:15 - ETIQUETA_FICTICIA: CUERPO_PRIVADO\n21/12/26, 9:16 - ETIQUETA_FICTICIA: <b>Literal</b> https://invalid.test 555000\n21/12/26, 9:16 - OTRA_ETIQUETA: Público\n";
    let mut session = parse(text);
    let review = session.review_range(1, 3).unwrap();
    let mut source = issue_v1(
        session
            .accept(&review, crate::test_support::ALL_CONFIRMED)
            .unwrap(),
        "DESTINO_LOCAL".into(),
    )
    .unwrap();
    let initial = source
        .decide_now(source.preview_initial_now(&[3]).unwrap(), APPROVE)
        .unwrap()
        .unwrap();
    let mut viewer = ViewerCase::open(verify_initial(&initial).unwrap());
    let request = viewer.make_request(2, &mut TestEntropy).unwrap();
    let grant = source
        .decide_now(source.preview_request_now(&request).unwrap(), APPROVE)
        .unwrap()
        .unwrap();
    viewer.incorporate(&grant).unwrap();
    viewer
}

/// IMP-15 e IMP-18: ni el texto ni el autor de la posición 1 llegan.
#[test]
fn imp15_position_never_delivered_stays_private_after_two_deliveries() {
    let viewer = viewer_after_two_deliveries();
    assert!(matches!(
        viewer.visible_lines()[0],
        VisibleLine::Private { position: 1 }
    ));
}

/// IMP-16 e IMP-18: el texto se ve literal y el alias es estable.
#[test]
fn imp16_revealed_position_shows_the_literal_text_and_its_alias() {
    let viewer = viewer_after_two_deliveries();
    assert!(
        matches!(&viewer.visible_lines()[1],VisibleLine::Revealed {position:2,alias,text} if alias=="A" && text=="<b>Literal</b> https://invalid.test 555000")
    );
}
