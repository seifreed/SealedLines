//! JSON estricto: sin claves repetidas, sin decimales ni exponentes, sin nada
//! detrás del valor y con profundidad acotada.
use serde::de::{self, DeserializeSeed, MapAccess, SeqAccess, Visitor};
use serde_json::{Map, Value};
use std::fmt;

const DEPTH: &str = "Profundidad excesiva";
const DUPLICATE: &str = "Clave repetida";
/// Niveles de listas y objetos anidados que se admiten.
const MAX_DEPTH: usize = 12;

/// Por qué una entrada no es JSON estricto.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Flaw {
    /// Hay algo detrás del valor.
    Trailing,
    /// No es JSON bien formado.
    Syntax,
    /// Demasiados niveles anidados.
    Depth,
    /// Un objeto repite una clave.
    DuplicateKey,
    /// Un valor que el formato no admite, como un decimal.
    Value,
}
impl Flaw {
    /// Palabra fija para el campo `reason` del registro.
    pub(crate) fn reason(self) -> &'static str {
        match self {
            Self::Trailing => "trailing",
            Self::Syntax => "syntax",
            Self::Depth => "depth",
            Self::DuplicateKey => "duplicate_key",
            Self::Value => "value",
        }
    }
}

/// Lee JSON estricto sin registrar nada: devuelve la categoría del rechazo
/// para que quien conoce el tipo de documento lo registre una sola vez.
pub(crate) fn parse_classified(bytes: &[u8]) -> Result<Value, Flaw> {
    let mut deserializer = serde_json::Deserializer::from_slice(bytes);
    let value = Seed(0).deserialize(&mut deserializer).map_err(classify)?;
    deserializer.end().map_err(|_| Flaw::Trailing)?;
    Ok(value)
}

/// Categoría fija del rechazo. El texto del error de serde solo se compara con
/// las dos constantes propias; nunca se registra, porque puede citar la entrada.
fn classify(error: serde_json::Error) -> Flaw {
    if !error.is_data() {
        return Flaw::Syntax;
    }
    let text = error.to_string();
    if text.starts_with(DEPTH) {
        Flaw::Depth
    } else if text.starts_with(DUPLICATE) {
        Flaw::DuplicateKey
    } else {
        Flaw::Value
    }
}

/// Lector de un valor a la profundidad dada.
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
        if self.0 >= MAX_DEPTH {
            return Err(de::Error::custom(DEPTH));
        }
        let mut values = Vec::new();
        while let Some(value) = a.next_element_seed(Seed(self.0 + 1))? {
            values.push(value);
        }
        Ok(Value::Array(values))
    }
    fn visit_map<A: MapAccess<'de>>(self, mut a: A) -> Result<Value, A::Error> {
        if self.0 >= MAX_DEPTH {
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
mod tests;
