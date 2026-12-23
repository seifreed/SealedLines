//! Diálogos nativos del adaptador.
use super::super::*;

/// El diálogo de guardar abre siempre en la carpeta de documentos: no hereda
/// la del archivo importado, que es la última que recuerda el sistema.
#[test]
fn el_dialogo_de_guardar_propone_la_carpeta_de_documentos() {
    let documents = std::env::temp_dir().join("documentos-ficticios");
    let dialog = format!("{:?}", save_dialog("entrega.slines", Some(&documents)));
    assert!(dialog.contains(&format!("starting_directory: Some({documents:?})")));
    assert!(dialog.contains(r#"file_name: Some("entrega.slines")"#));
}

/// Sin carpeta de documentos no se inventa ninguna.
#[test]
fn el_dialogo_de_guardar_no_inventa_carpeta_si_no_hay_documentos() {
    let dialog = format!("{:?}", save_dialog("entrega.slines", None));
    assert!(dialog.contains("starting_directory: None"));
}
