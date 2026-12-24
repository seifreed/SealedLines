//! Doradas del contrato IPC compartidas con la interfaz: los JSON de
//! `tests/golden/`. Las pruebas de este crate afirman que el núcleo lee o
//! escribe exactamente cada entrada, y las de `ui/src/ipc/` que los tipos de
//! la interfaz son esas mismas entradas (decisión 0030).
use serde_json::{Map, Value};

/// Una dorada compartida: un objeto JSON con una entrada por nombre.
pub(crate) struct Golden(Map<String, Value>);

/// Lee el texto de una dorada. Si no fuera un objeto JSON queda vacía y
/// toda comparación con ella falla.
pub(crate) fn read(text: &str) -> Golden {
    Golden(serde_json::from_str(text).unwrap_or_default())
}

/// El JSON `text`, leído: se compara por valor, sin depender de espacios.
pub(crate) fn value(text: &str) -> Value {
    serde_json::from_str(text).unwrap_or_default()
}

impl Golden {
    /// La entrada `name`; nula si la dorada no la tiene.
    pub(crate) fn entry(&self, name: &str) -> &Value {
        self.0.get(name).unwrap_or(&Value::Null)
    }
    /// Nombres de las entradas, en orden alfabético.
    pub(crate) fn names(&self) -> Vec<&str> {
        self.0.keys().map(String::as_str).collect()
    }
}
