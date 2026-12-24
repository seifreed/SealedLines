//! Intercambio por códigos QR animados: los mismos bytes del archivo de
//! intercambio, troceados en tramas. Aquí no se verifica ninguna firma: lo
//! recompuesto entra después por el verificador de siempre. Tampoco se
//! dibuja ni se lee ningún código: eso lo hace un adaptador, y aquí están
//! las tramas y la regla de qué deja cada lectura.
mod assembler;
pub(crate) mod frame;
mod image;

use std::fmt;

pub use assembler::{Assembler, Reading};
pub use frame::{MAX_TRANSFER, check_size, split as frames};
pub use image::{MAX_PIXELS, Matrix, check_image};

#[cfg(test)]
use assembler::Progress;

/// Motivo por el que un envío por códigos no se puede preparar o leer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CodeError {
    /// No hay nada que enviar.
    Empty,
    /// El archivo no cabe en el número máximo de tramas.
    TooLarge,
    /// El código leído no es una trama válida de SealedLines.
    Frame,
    /// La trama declara una versión de formato desconocida.
    Version,
    /// La trama es válida pero pertenece a otro envío.
    Foreign,
    /// El conjunto recompuesto no coincide con la huella anunciada.
    Digest,
    /// La imagen entregada al lector no tiene una forma admitida.
    Image,
}
impl CodeError {
    /// Código estable para diagnóstico; no contiene datos del usuario.
    pub fn code(self) -> &'static str {
        match self {
            Self::Empty => "QR_EMPTY",
            Self::TooLarge => "QR_TOO_LARGE",
            Self::Frame => "QR_FRAME",
            Self::Version => "QR_VERSION",
            Self::Foreign => "QR_FOREIGN",
            Self::Digest => "QR_DIGEST",
            Self::Image => "QR_IMAGE",
        }
    }
}
/// Se escribe como su código estable: el texto para la persona lo redacta
/// la interfaz en su idioma, a partir de la clave que le llega.
impl fmt::Display for CodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.code())
    }
}
impl std::error::Error for CodeError {}

#[cfg(test)]
mod tests;
