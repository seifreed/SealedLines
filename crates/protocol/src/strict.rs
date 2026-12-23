use serde::de::{self, DeserializeSeed, MapAccess, SeqAccess, Visitor};
use serde_json::{Map, Value};
use std::fmt;

const DEPTH: &str = "Profundidad excesiva";
const DUPLICATE: &str = "Clave repetida";

/// Lee JSON estricto sin registrar nada: devuelve la categoría del rechazo
/// para que quien conoce el tipo de documento lo registre una sola vez.
pub(crate) fn parse_classified(bytes: &[u8]) -> Result<Value, &'static str> {
    let mut deserializer = serde_json::Deserializer::from_slice(bytes);
    let value = Seed(0).deserialize(&mut deserializer).map_err(classify)?;
    deserializer.end().map_err(|_| "trailing")?;
    Ok(value)
}

/// Categoría fija del rechazo. El texto del error de serde solo se compara con
/// las dos constantes propias; nunca se registra, porque puede citar la entrada.
fn classify(error: serde_json::Error) -> &'static str {
    if !error.is_data() {
        return "syntax";
    }
    let text = error.to_string();
    if text.starts_with(DEPTH) {
        "depth"
    } else if text.starts_with(DUPLICATE) {
        "duplicate_key"
    } else {
        "value"
    }
}

struct Seed(usize);
impl<'de> DeserializeSeed<'de> for Seed {
    type Value = Value;
    fn deserialize<D: de::Deserializer<'de>>(self, d: D) -> Result<Value, D::Error> {
        d.deserialize_any(self)
    }
}
impl<'de> Visitor<'de> for Seed {
    type Value = Value;
    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("JSON v1 estricto")
    }
    fn visit_bool<E: de::Error>(self, v: bool) -> Result<Value, E> {
        Ok(Value::Bool(v))
    }
    fn visit_i64<E: de::Error>(self, v: i64) -> Result<Value, E> {
        Ok(v.into())
    }
    fn visit_u64<E: de::Error>(self, v: u64) -> Result<Value, E> {
        Ok(v.into())
    }
    fn visit_str<E: de::Error>(self, v: &str) -> Result<Value, E> {
        Ok(v.into())
    }
    fn visit_string<E: de::Error>(self, v: String) -> Result<Value, E> {
        Ok(v.into())
    }
    fn visit_unit<E: de::Error>(self) -> Result<Value, E> {
        Ok(Value::Null)
    }
    fn visit_seq<A: SeqAccess<'de>>(self, mut a: A) -> Result<Value, A::Error> {
        if self.0 >= 12 {
            return Err(de::Error::custom(DEPTH));
        }
        let mut values = Vec::new();
        while let Some(value) = a.next_element_seed(Seed(self.0 + 1))? {
            values.push(value);
        }
        Ok(Value::Array(values))
    }
    fn visit_map<A: MapAccess<'de>>(self, mut a: A) -> Result<Value, A::Error> {
        if self.0 >= 12 {
            return Err(de::Error::custom(DEPTH));
        }
        let mut values = Map::new();
        while let Some(key) = a.next_key::<String>()? {
            if values.contains_key(&key) {
                return Err(de::Error::custom(DUPLICATE));
            }
            values.insert(key, a.next_value_seed(Seed(self.0 + 1))?);
        }
        Ok(Value::Object(values))
    }
}

#[cfg(test)]
mod tests {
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
            assert_eq!(parse_classified(bytes).unwrap_err(), reason);
        }
    }
}
