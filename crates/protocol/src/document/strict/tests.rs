use super::*;
use crate::Error;
fn parse(bytes: &[u8]) -> Result<Value, Error> {
    parse_classified(bytes).map_err(|_| Error::Format)
}
#[test]
fn v13_strict_json() {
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
    assert!(parse(format!("{}0{}", "[".repeat(12), "]".repeat(12)).as_bytes()).is_ok());
    assert!(parse(format!("{}0{}", "[".repeat(13), "]".repeat(13)).as_bytes()).is_err());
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
