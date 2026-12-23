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

/// Operación del protocolo: el valor de `kind` en sobres y entregas.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Operation {
    /// Primera entrega de un recibo, con la clave pública.
    Initial,
    /// Ampliación concedida a una petición.
    Grant,
    /// Petición de una posición privada.
    Request,
}

impl Operation {
    /// Nombre tal como viaja en los documentos y en el registro.
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Initial => "initial",
            Self::Grant => "grant",
            Self::Request => "request",
        }
    }
}
