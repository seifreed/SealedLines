//! De la conversación importada a dos entregas verificadas.
use super::*;

#[test]
fn imp15_imp16_imp18_import_to_two_deliveries() {
    let text = "21/12/26, 9:15 - ETIQUETA_FICTICIA: CUERPO_PRIVADO\n21/12/26, 9:16 - ETIQUETA_FICTICIA: <b>Literal</b> https://invalid.test 555000\n21/12/26, 9:16 - OTRA_ETIQUETA: Público\n";
    let mut session = parse(text);
    let review = session.review_range(1, 3).unwrap();
    let mut source = issue_v1(
        session.accept(&review, Confirmations::ALL).unwrap(),
        "DESTINO_LOCAL".into(),
    )
    .unwrap();
    let initial = source
        .decide_now(source.preview_initial_now(&[3]).unwrap(), APPROVE)
        .unwrap()
        .unwrap();
    let mut viewer = ViewerCase::open(verify_initial(&initial).unwrap()).unwrap();
    let request = viewer.make_request(2).unwrap();
    let grant = source
        .decide_now(source.preview_request_now(&request).unwrap(), APPROVE)
        .unwrap()
        .unwrap();
    viewer.incorporate(&grant).unwrap();
    assert!(matches!(
        viewer.visible_lines()[0],
        VisibleLine::Private { position: 1 }
    ));
    assert!(
        matches!(&viewer.visible_lines()[1],VisibleLine::Revealed {position:2,alias,text} if alias=="A" && text=="<b>Literal</b> https://invalid.test 555000")
    );
}
