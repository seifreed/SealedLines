//! Lo que el núcleo escribe hacia la interfaz, listo para compararlo con una
//! dorada compartida.
use serde_json::Value;

/// Lo que el núcleo escribe, como valor JSON: se compara con la dorada por
/// valor, sin depender de espacios. Si no se pudiera escribir, la prueba
/// falla aquí.
pub(crate) fn written<T: serde::Serialize>(said: T) -> Value {
    let value = serde_json::to_value(said);
    assert!(value.is_ok(), "el núcleo no pudo escribir el valor");
    value.unwrap_or_default()
}
