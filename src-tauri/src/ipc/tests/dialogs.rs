//! Diálogos nativos del adaptador.
use super::super::dialogs::save_dialog;

/// El diálogo de guardar abre siempre en la carpeta de documentos: no hereda
/// la del archivo importado, que es la última que recuerda el sistema.
#[test]
fn save_dialog_proposes_the_documents_folder() {
    let documents = std::env::temp_dir().join("documentos-ficticios");
    let dialog = format!(
        "{:?}",
        save_dialog(Some("entrega.slines"), Some(&documents))
    );
    assert!(dialog.contains(&format!("starting_directory: Some({documents:?})")));
    assert!(dialog.contains(r#"file_name: Some("entrega.slines")"#));
}

/// Sin carpeta de documentos no se inventa ninguna.
#[test]
fn save_dialog_invents_no_folder_without_documents() {
    let dialog = format!("{:?}", save_dialog(Some("entrega.slines"), None));
    assert!(dialog.contains("starting_directory: None"));
}

/// Sin nombre de la interfaz el diálogo no propone ninguno: el adaptador no
/// escribe textos por su cuenta. El filtro es siempre el de los archivos de
/// intercambio.
#[test]
fn save_dialog_without_a_name_proposes_none() {
    let dialog = format!("{:?}", save_dialog(None, None));
    assert!(dialog.contains("file_name: None"), "{dialog}");
    assert!(dialog.contains(r#"extensions: ["slines"]"#), "{dialog}");
}
