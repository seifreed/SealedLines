//! Lo que el núcleo escribe hacia la interfaz, listo para compararlo con una
//! dorada compartida.
use serde_json::Value;

/// Lo que el núcleo escribe, como valor JSON: se compara con la dorada por
/// valor, sin depender de espacios. Si no se pudiera escribir queda nulo y
/// la comparación falla.
pub(crate) fn written<T: serde::Serialize>(said: T) -> Value {
    serde_json::to_value(said).unwrap_or_default()
}
