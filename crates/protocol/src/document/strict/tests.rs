//! JSON estricto: lo que no se admite y con qué categoría se rechaza.
use super::*;
use crate::Error;
fn parse(bytes: &[u8]) -> Result<Value, Error> {
    parse_classified(bytes).map_err(|_| Error::Format)
}
#[test]
fn v13_duplicate_keys_non_integers_trailing_data_bom_and_bad_utf8_are_rejected() {
    for bytes in [
        b"{\"a\":1,\"\\u0061\":2}".as_slice(),
        b"[1.0]",
        b"[1e0]",
        b"{}{}",
        b"\xef\xbb\xbf{}",
        b"[\"\xff\"]",
    ] {
        assert!(parse(bytes).is_err());
    }
}

#[test]
fn v13_depth_of_twelve_is_read_and_thirteen_is_rejected() {
    assert!(parse(format!("{}0{}", "[".repeat(12), "]".repeat(12)).as_bytes()).is_ok());
    assert!(parse(format!("{}0{}", "[".repeat(13), "]".repeat(13)).as_bytes()).is_err());
}

#[test]
fn v13_plain_object_with_text_and_integer_is_read() {
    assert!(parse(r#"{"texto":"Texto sintético\nsegunda línea","n":256}"#.as_bytes()).is_ok());
}

#[test]
fn rejection_category_is_a_fixed_token() {
    let deep = format!("{}0{}", "[".repeat(13), "]".repeat(13));
    for (bytes, reason) in [
        (deep.as_bytes(), "depth"),
        (b"{\"a\":1,\"a\":2}".as_slice(), "duplicate_key"),
        (b"[1.5]", "value"),
        (b"[\"a\"", "syntax"),
        (b"[\"\xff\"]", "syntax"),
        // El texto de la entrada no puede hacerse pasar por una categoría.
        (b"{\"Profundidad excesiva\":", "syntax"),
        (b"[\"Clave repetida\", 1.5]", "value"),
        (b"{}{}", "trailing"),
    ] {
        assert_eq!(parse_classified(bytes).unwrap_err().reason(), reason);
    }
}
