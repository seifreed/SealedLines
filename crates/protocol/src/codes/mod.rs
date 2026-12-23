//! Intercambio por códigos QR animados: los mismos bytes del archivo de
//! intercambio, troceados en tramas. Aquí no se verifica ninguna firma: lo
//! recompuesto entra después por el verificador de siempre.
mod assembler;
pub(crate) mod frame;
mod qr;

use std::fmt;

pub use assembler::{Assembler, Progress, Reading};
pub use frame::{MAX_TRANSFER, check_size};
pub use qr::{MAX_PIXELS, Matrix, matrices, read_image};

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
impl fmt::Display for CodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Empty => "No hay nada que mostrar como códigos",
            Self::TooLarge => {
                "Esta salida es demasiado grande para mostrarla como códigos. Guárdala como archivo"
            }
            Self::Frame => "Ese código no pertenece a un intercambio de SealedLines",
            Self::Version => {
                "Los códigos usan un formato de otra versión. Usa el intercambio por archivo"
            }
            Self::Foreign => {
                "Ese código pertenece a otro envío. Cancela la lectura y vuelve a empezar"
            }
            Self::Digest => {
                "Los códigos leídos no forman un envío íntegro. La lectura empieza de nuevo"
            }
            Self::Image => "No se pudo leer la imagen de la cámara",
        })
    }
}
impl std::error::Error for CodeError {}

#[cfg(test)]
mod tests;
