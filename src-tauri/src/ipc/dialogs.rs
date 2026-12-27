//! Diálogos nativos de archivo del adaptador.
use sealedlines_desktop::{Dialogs, FileKind, payload::DialogLabel};
use std::path::{Path, PathBuf};

/// Diálogos nativos de archivo. Se abren con el controlador libre: si la
/// sesión se revoca mientras están abiertos, el almacén se cierra en el acto
/// y el núcleo descarta la elección al recibirla.
pub(super) struct NativeDialogs<'a> {
    /// Carpeta que propone el diálogo de guardar una salida.
    pub(super) exports: Option<&'a Path>,
}

/// Extensiones que el diálogo de elegir ofrece para cada clase de archivo.
/// El nombre del filtro no está aquí: lo envía la interfaz en su idioma.
fn extensions(kind: FileKind) -> &'static [&'static str] {
    match kind {
        FileKind::Transcript => &["txt", "json"],
        FileKind::Exchange => &["slines"],
    }
}

/// Diálogo para guardar una salida. Abre siempre en `exports`: sin fijarla,
/// el sistema propone la última carpeta usada, que suele ser la del archivo
/// importado, y una entrega acabaría junto a la conversación original sin
/// que nadie lo haya elegido.
///
/// `name` es el nombre que la interfaz redactó para la salida, con su
/// extensión; sin él no se propone ninguno, porque el núcleo no escribe
/// textos. El nombre del producto que lleva el filtro no es un texto.
pub(super) fn save_dialog(name: Option<&str>, exports: Option<&Path>) -> rfd::FileDialog {
    let dialog = rfd::FileDialog::new().add_filter("SealedLines", extensions(FileKind::Exchange));
    let dialog = match name {
        Some(name) => dialog.set_file_name(name),
        None => dialog,
    };
    match exports {
        Some(directory) => dialog.set_directory(directory),
        None => dialog,
    }
}

/// Diálogo para elegir un archivo de la clase `kind`: solo ofrece sus
/// extensiones, bajo el nombre de filtro que redactó la interfaz.
pub(super) fn open_dialog(kind: FileKind, filter: &DialogLabel) -> rfd::FileDialog {
    rfd::FileDialog::new().add_filter(filter.as_str(), extensions(kind))
}

impl Dialogs for NativeDialogs<'_> {
    fn open(&self, kind: FileKind, filter: &DialogLabel) -> Option<PathBuf> {
        open_dialog(kind, filter).pick_file()
    }
    fn save(&self, name: Option<&str>) -> Option<PathBuf> {
        save_dialog(name, self.exports).save_file()
    }
}
