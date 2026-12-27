//! Líneas de una conversación tal como viajan entre los módulos.
use crate::limits::{ESCAPED_TEXT_LIMIT, TEXT_LIMIT};

/// Comillas que encierran una cadena JSON.
const JSON_QUOTES: usize = 2;

/// Si un texto cabe en un mensaje emitido: en el límite del texto y, escrito
/// como cadena JSON, en el de su revelación. Un texto que pasara lo primero
/// y no lo segundo se firmaría en una revelación que nadie, ni quien la
/// emite, puede leer. Lo escribe el mismo codificador que escribe la
/// revelación, para medir lo que de verdad ocupa.
fn text_fits(text: &str) -> bool {
    text.len() <= TEXT_LIMIT
        && serde_json::to_string(text)
            .is_ok_and(|written| written.len() <= ESCAPED_TEXT_LIMIT + JSON_QUOTES)
}

/// Caracteres que ningún mensaje lleva: el nulo y el retorno de carro. El
/// importador unifica antes los saltos de línea, así que un retorno de carro
/// que quede no es un salto.
const UNSHOWABLE: [char; 2] = ['\0', '\r'];

/// Si un texto lleva un carácter que ningún mensaje puede llevar.
pub(crate) fn has_unshowable(text: &str) -> bool {
    text.contains(UNSHOWABLE)
}

/// Si un texto es un mensaje que se puede enseñar: tiene algo que ver y
/// ningún carácter de los que un mensaje no lleva. Es la regla de quien lee
/// una revelación, y la mitad de la de quien emite ([`text_is_message`]).
pub(crate) fn text_shows(text: &str) -> bool {
    !text.trim().is_empty() && !has_unshowable(text)
}

/// Si un texto puede emitirse como mensaje: se puede enseñar y cabe. La
/// aplican por igual el importador, que no deja elegir el que no lo cumple,
/// y la emisión, que lo rechaza como borrador.
pub(crate) fn text_is_message(text: &str) -> bool {
    text_shows(text) && text_fits(text)
}

/// Mensaje fijado por la fuente: alias del participante y texto. No conserva
/// nada de la cabecera del archivo original: ni la fecha ni el nombre, que el
/// alias sustituye.
#[derive(Clone, PartialEq, Eq)]
pub struct FrozenLine {
    /// Letra que sustituye al nombre del participante.
    pub alias: String,
    /// Texto del mensaje.
    pub text: String,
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

/// Clase de entrega: la inicial abre el expediente, una ampliación lo extiende.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeliveryKind {
    /// Primera entrega de un recibo.
    Initial,
    /// Ampliación concedida a una petición.
    Grant,
}
impl DeliveryKind {
    /// Clase de entrega de una operación; una petición no es una entrega.
    pub fn of(operation: Operation) -> Option<Self> {
        match operation {
            Operation::Initial => Some(Self::Initial),
            Operation::Grant => Some(Self::Grant),
            Operation::Request => None,
        }
    }
    /// Operación del protocolo a la que corresponde.
    pub fn operation(self) -> Operation {
        match self {
            Self::Initial => Operation::Initial,
            Self::Grant => Operation::Grant,
        }
    }
}
