//! Códigos para la cámara del otro equipo: dibujarlos y leerlos.
use sealedlines_protocol::codes::{CodeError, Matrix};

/// Quien dibuja códigos para la cámara del otro equipo.
pub trait CodeDrawer {
    /// El código que lleva `frame` como contenido en bruto.
    fn draw(&self, frame: &[u8]) -> Result<Matrix, CodeError>;
}

/// Quien busca códigos en una imagen de cámara.
pub trait CodeReader {
    /// Contenido en bruto de cada código de una imagen de luminancia (un
    /// byte por píxel, por filas) cuya forma ya se comprobó. Sin códigos, la
    /// lista está vacía. No conserva la imagen.
    fn read(&self, width: usize, height: usize, luma: &[u8]) -> Result<Vec<Vec<u8>>, CodeError>;
}

/// Todo lo que un adaptador de códigos ofrece: dibujarlos y leerlos.
pub trait Codes: CodeDrawer + CodeReader {}
impl<T: CodeDrawer + CodeReader> Codes for T {}
