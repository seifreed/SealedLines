//! Líneas de una conversación tal como viajan entre los módulos.

/// Mensaje fijado por la fuente: alias del participante y texto.
#[derive(Clone, PartialEq, Eq)]
pub struct FrozenLine {
    /// Letra que sustituye al nombre del participante.
    pub alias: String,
    /// Texto del mensaje.
    pub text: String,
}
impl FrozenLine {
    /// Fechas de la cabecera del archivo original que conserva un mensaje
    /// fijado y que, por tanto, puede dejar a la vista una entrega. Al
    /// aceptar un tramo solo quedan el alias y el texto: ninguna.
    pub const HEADER_DATES: usize = 0;
    /// Nombres de la cabecera del archivo original que conserva un mensaje
    /// fijado: ninguno, el alias los sustituye.
    pub const HEADER_NAMES: usize = 0;
}

/// Posición de un recibo tal como la ve quien lo lee.
#[derive(Clone, PartialEq, Eq)]
pub enum VisibleLine {
    /// Posición sin revelar: puede ser un mensaje o, en la v2, relleno.
    Private {
        /// Posición en el recibo, desde 1.
        position: u16,
    },
    /// Posición revelada por una entrega.
    Revealed {
        /// Posición en el recibo, desde 1.
        position: u16,
        /// Alias del participante.
        alias: String,
        /// Texto del mensaje.
        text: String,
    },
}

/// Operación del protocolo: el valor de `kind` en sobres y entregas.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Operation {
    /// Primera entrega de un recibo, con la clave pública.
    Initial,
    /// Ampliación concedida a una petición.
    Grant,
    /// Petición de una posición privada.
    Request,
}

impl Operation {
    /// Todas las operaciones, en el orden en que ocurren.
    const ALL: [Self; 3] = [Self::Initial, Self::Request, Self::Grant];

    /// Nombre tal como viaja en los documentos y en el registro.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Initial => "initial",
            Self::Grant => "grant",
            Self::Request => "request",
        }
    }
    /// Operación que nombra `name`; `None` si no es ninguna.
    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|operation| operation.as_str() == name)
    }
}
