//! Líneas de una conversación tal como viajan entre los módulos.

/// Mensaje fijado por la fuente: alias del participante y texto.
#[derive(Clone, PartialEq, Eq)]
pub struct FrozenLine {
    pub alias: String,
    pub text: String,
}

/// Posición de un recibo tal como la ve quien lo lee.
#[derive(Clone, PartialEq, Eq)]
pub enum VisibleLine {
    Private {
        position: u16,
    },
    Revealed {
        position: u16,
        alias: String,
        text: String,
    },
}
