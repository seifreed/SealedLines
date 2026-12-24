//! Apoyo que comparten las pruebas del adaptador.
use serde_json::Value;
use std::path::PathBuf;

/// Carpeta temporal de una prueba y, dentro, la de sus almacenes, que nada
/// crea hasta que un controlador escribe en ella. Todo se borra al soltar la
/// carpeta temporal, pase la prueba o no.
pub(crate) fn scratch() -> (tempfile::TempDir, PathBuf) {
    let temp = tempfile::tempdir().expect("carpeta temporal");
    let root = temp.path().join("almacenes");
    (temp, root)
}

/// Los eventos capturados, en el JSON con el que se escriben en el registro:
/// para buscar en ellos lo que no debe salir.
pub(crate) fn logged_json(events: &[Value]) -> String {
    serde_json::to_string(events).expect("eventos en JSON")
}
