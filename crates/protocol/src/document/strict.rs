//! JSON estricto: sin claves repetidas, sin decimales ni exponentes, sin nada
//! detrás del valor y con profundidad acotada.
use serde::de::{self, DeserializeSeed, MapAccess, SeqAccess, Visitor};
use serde_json::{Map, Value};
use std::{cell::Cell, fmt};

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
    let refused = Cell::new(None);
    let seed = Seed {
        depth: 0,
        refused: &refused,
    };
    let mut deserializer = serde_json::Deserializer::from_slice(bytes);
    let value = seed
        .deserialize(&mut deserializer)
        .map_err(|error| classify(&error, refused.get()))?;
    deserializer.end().map_err(|_| Flaw::Trailing)?;
    Ok(value)
}

/// Categoría fija del rechazo. Los dos rechazos propios del lector quedan
/// anotados al producirse; del error de serde solo se mira su clase, nunca su
/// texto, que puede citar la entrada.
fn classify(error: &serde_json::Error, refused: Option<Flaw>) -> Flaw {
    match refused {
        Some(flaw) => flaw,
        None if error.is_data() => Flaw::Value,
        None => Flaw::Syntax,
    }
}

/// Lector de un valor a la profundidad dada. `refused` es donde anota el
/// rechazo propio que detiene la lectura.
#[derive(Clone, Copy)]
struct Seed<'a> {
    depth: usize,
    refused: &'a Cell<Option<Flaw>>,
}
impl Seed<'_> {
    /// El lector de un valor anidado en este.
    fn deeper(self) -> Self {
        Self {
            depth: self.depth + 1,
            ..self
        }
    }
    /// Detiene la lectura con un rechazo propio y lo deja anotado.
    fn refuse<E: de::Error>(self, flaw: Flaw) -> E {
        self.refused.set(Some(flaw));
        E::custom(flaw.reason())
    }
}
impl<'de> DeserializeSeed<'de> for Seed<'_> {
    type Value = Value;
    fn deserialize<D: de::Deserializer<'de>>(self, d: D) -> Result<Value, D::Error> {
        d.deserialize_any(self)
    }
}
impl<'de> Visitor<'de> for Seed<'_> {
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
    fn visit_unit<E: de::Error>(self) -> Result<Value, E> {
        Ok(Value::Null)
    }
    fn visit_seq<A: SeqAccess<'de>>(self, mut a: A) -> Result<Value, A::Error> {
        if self.depth >= MAX_DEPTH {
            return Err(self.refuse(Flaw::Depth));
        }
        let mut values = Vec::new();
        while let Some(value) = a.next_element_seed(self.deeper())? {
            values.push(value);
        }
        Ok(Value::Array(values))
    }
    fn visit_map<A: MapAccess<'de>>(self, mut a: A) -> Result<Value, A::Error> {
        if self.depth >= MAX_DEPTH {
            return Err(self.refuse(Flaw::Depth));
        }
        let mut values = Map::new();
        while let Some(key) = a.next_key::<String>()? {
            if values.contains_key(&key) {
                return Err(self.refuse(Flaw::DuplicateKey));
            }
            values.insert(key, a.next_value_seed(self.deeper())?);
        }
        Ok(Value::Object(values))
    }
}

#[cfg(test)]
mod tests;
