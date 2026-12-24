//! Telegram: el texto oculto se avisa, los fragmentos mal formados se
//! rechazan y el identificador del autor se lee en las formas que exporta.
use super::*;
use crate::shown::{Fragment, fragments};

/// El mensaje de muestra con otro cuerpo, escrito tal cual dentro del JSON.
fn message_saying(body: &str) -> String {
    message("").replace("Texto ficticio", body)
}

/// Un carácter invisible en un mensaje de Telegram se avisa y se señala
/// igual que en uno de WhatsApp, venga escrito tal cual o como escape JSON.
#[test]
fn telegram_invisible_character_is_warned_and_marked() {
    for body in ["antes\u{200b}después", "antes\\u200bdespués"] {
        let session = telegram(&message_saying(body)).unwrap();
        let record = &session.records()[0];
        assert_eq!(record.text, "antes\u{200b}después");
        assert!(record.warnings.contains(&Warning::Invisible), "{body}");
        assert!(fragments(&record.text).contains(&Fragment::Invisible('\u{200b}')));
    }
}

#[test]
fn telegram_message_without_invisible_characters_is_not_warned() {
    let session = telegram(&message("")).unwrap();
    assert!(!session.records()[0].warnings.contains(&Warning::Invisible));
}

/// El aviso llega a la revisión del tramo, que es donde la persona lo confirma.
#[test]
fn telegram_invisible_character_reaches_the_review_of_its_range() {
    let mut session = telegram(&message_saying("antes\u{202e}después")).unwrap();
    let review = session.review_range(1, 1).unwrap();
    assert!(review.warnings().contains(&Warning::Invisible));
}

/// Un fragmento con la clave `text` repetida no se lee: no hay forma de
/// saber cuál de los dos textos enseñaba Telegram.
#[test]
fn telegram_fragment_with_a_repeated_text_key_is_rejected() {
    let repeated = message("").replace(
        r#""text":"Texto ficticio""#,
        r#""text":[{"type":"bold","text":"uno","text":"otro"}]"#,
    );
    let (result, events) = capture(|| telegram(&repeated).map(|_| ()));
    assert!(matches!(result, Err(ImportError::Json)));
    let rejected = named(&events, "import.rejected");
    assert_eq!(rejected.len(), 1);
    assert_eq!(rejected[0]["level"], "WARN");
    assert_eq!(rejected[0]["reason"], "json");
    assert_eq!(rejected[0]["error_code"], "IMP_JSON");
}

/// El mismo fragmento con la clave una sola vez se lee.
#[test]
fn telegram_fragment_with_its_text_once_is_read() {
    let once = message("").replace(
        r#""text":"Texto ficticio""#,
        r#""text":["antes ",{"type":"bold","text":"uno"}]"#,
    );
    assert_eq!(telegram(&once).unwrap().records()[0].text, "antes uno");
}

/// Un fragmento es texto o un objeto con texto; un autor, texto, número o
/// nulo. Lo demás no es una exportación de Telegram.
#[test]
fn telegram_fragment_or_author_identifier_of_another_type_is_rejected() {
    for wrong in [
        message("").replace(r#""text":"Texto ficticio""#, r#""text":["antes",5]"#),
        message("").replace(r#""from_id":"user1""#, r#""from_id":true"#),
        message("").replace(r#""from_id":"user1""#, r#""from_id":["user1"]"#),
    ] {
        assert!(
            matches!(telegram(&wrong), Err(ImportError::Json)),
            "{wrong}"
        );
    }
}

/// Las exportaciones antiguas escriben el identificador como número, que
/// puede ser negativo; sin identificador el autor se distingue por su nombre.
#[test]
fn telegram_author_identifier_is_read_as_text_number_or_absent() {
    for (written, read) in [
        (r#""user1""#, Some("user1")),
        ("7", Some("7")),
        ("-7", Some("-7")),
        ("null", None),
    ] {
        let source =
            message("").replace(r#""from_id":"user1""#, &format!(r#""from_id":{written}"#));
        let session = telegram(&source).unwrap();
        assert_eq!(session.records()[0].identity.as_deref(), read, "{written}");
    }
}

/// Dos autores con el mismo nombre e identificadores numéricos de distinto
/// signo no son el mismo participante.
#[test]
fn telegram_namesakes_with_numeric_identifiers_do_not_share_an_alias() {
    let first = message("").replace(r#""from_id":"user1""#, r#""from_id":7"#);
    let second = message("").replace(r#""from_id":"user1""#, r#""from_id":-7"#);
    let mut session = telegram(&format!("{first},{second}")).unwrap();
    let review = session.review_range(1, 2).unwrap();
    assert_eq!(review.rows()[0].alias, "A");
    assert_eq!(review.rows()[1].alias, "B");
}

/// El rechazo por un carácter de control escapado en el texto dice su motivo.
#[test]
fn log_telegram_control_character_is_rejected_naming_the_check() {
    for escape in ["\\u0000", "\\r"] {
        let control = message_saying(&format!("a{escape}b"));
        let (result, events) = capture(|| telegram(&control).map(|_| ()));
        assert!(matches!(result, Err(ImportError::Encoding)));
        let rejected = named(&events, "import.rejected");
        assert_eq!(rejected.len(), 1, "{escape}");
        assert_eq!(rejected[0]["reason"], "control");
        assert_eq!(rejected[0]["error_code"], "IMP_ENCODING");
    }
}

/// El año primero no es una respuesta: lo demuestra el archivo o no vale.
/// La sesión sigue preguntando y sin revisar nada.
#[test]
fn year_first_is_not_an_answer_to_the_date_question() {
    let mut session = parse("3/4/26, 9:15 - Iris: Texto ficticio");
    let question = session.date_question();
    assert!(question.is_some());
    assert!(matches!(
        session.set_date_order(DateOrder::YearFirst),
        Err(ImportError::DateOrder)
    ));
    assert_eq!(session.date_question(), question);
    assert!(matches!(
        session.review_range(1, 1),
        Err(ImportError::DateOrder)
    ));
}
