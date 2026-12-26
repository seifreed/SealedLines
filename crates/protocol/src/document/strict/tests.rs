//! JSON estricto: lo que no se admite y con qué categoría se rechaza.
use super::*;
#[test]
fn v13_duplicate_keys_non_integers_trailing_data_bom_and_bad_utf8_are_rejected() {
    // La clave repetida lo es también escrita con un escape.
    for (bytes, flaw) in [
        (b"{\"a\":1,\"\\u0061\":2}".as_slice(), Flaw::DuplicateKey),
        (b"[1.0]", Flaw::Value),
        (b"[1e0]", Flaw::Value),
        (b"{}{}", Flaw::Trailing),
        (b"\xef\xbb\xbf{}", Flaw::Syntax),
        (b"[\"\xff\"]", Flaw::Syntax),
    ] {
        assert_eq!(parse_classified(bytes), Err(flaw), "{bytes:?}");
    }
}

#[test]
fn v13_depth_of_twelve_is_read_and_thirteen_is_rejected() {
    let nested = |depth: usize| format!("{}0{}", "[".repeat(depth), "]".repeat(depth));
    assert!(parse_classified(nested(12).as_bytes()).is_ok());
    assert_eq!(parse_classified(nested(13).as_bytes()), Err(Flaw::Depth));
}

#[test]
fn v13_plain_object_with_text_and_integer_is_read() {
    let plain = r#"{"texto":"Texto sintético\nsegunda línea","n":256}"#;
    assert_eq!(
        parse_classified(plain.as_bytes()),
        Ok(serde_json::json!({"texto": "Texto sintético\nsegunda línea", "n": 256}))
    );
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
        (b"{\"depth\":", "syntax"),
        (b"[\"duplicate_key\", 1.5]", "value"),
        (b"{}{}", "trailing"),
    ] {
        assert_eq!(parse_classified(bytes).unwrap_err().reason(), reason);
    }
}

/// Los valores que el formato admite se leen como son: lógicos, nulo,
/// enteros con signo y texto, con o sin escapes.
#[test]
fn admitted_scalars_are_read_as_they_are() {
    for (bytes, value) in [
        (b"true".as_slice(), serde_json::json!(true)),
        (b"false", serde_json::json!(false)),
        (b"null", serde_json::json!(null)),
        (b"-7", serde_json::json!(-7)),
        (b"7", serde_json::json!(7)),
        (br#""a\nb""#, serde_json::json!("a\nb")),
    ] {
        assert_eq!(parse_classified(bytes), Ok(value));
    }
}

/// La profundidad cuenta igual en objetos que en listas.
#[test]
fn depth_of_objects_is_bounded_like_that_of_lists() {
    let nested = |depth: usize| format!("{}0{}", r#"{"a":"#.repeat(depth), "}".repeat(depth));
    assert!(parse_classified(nested(12).as_bytes()).is_ok());
    assert_eq!(
        parse_classified(nested(13).as_bytes())
            .unwrap_err()
            .reason(),
        "depth"
    );
}
