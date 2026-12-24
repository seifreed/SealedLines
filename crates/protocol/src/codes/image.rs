//! Lo que el intercambio por códigos fija de las imágenes: la matriz de un
//! código y la forma de una imagen de cámara admisible. Dibujar un código o
//! buscarlo en una imagen no es cosa del dominio: lo hace un adaptador.
use super::CodeError;

/// Píxeles máximos de una imagen de cámara entregada al lector.
pub const MAX_PIXELS: usize = 1_000_000;
/// Lado mínimo, en píxeles, de una imagen en la que cabe un código.
const MIN_SIDE: usize = 32;

/// Matriz de un código QR: `size` módulos por lado y, por filas, si cada
/// módulo es oscuro. Cómo se dibuja o se envía a una pantalla es cosa de
/// quien la presenta.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Matrix {
    /// Módulos por lado.
    pub size: usize,
    /// Un valor por módulo, por filas: `true` es oscuro.
    pub dark: Vec<bool>,
}

/// Comprueba que una imagen de luminancia (un byte por píxel, por filas) de
/// `length` bytes tiene una forma admitida: lados suficientes, sin superar
/// [`MAX_PIXELS`] y con un byte por píxel.
pub fn check_image(width: usize, height: usize, length: usize) -> Result<(), CodeError> {
    let pixels = width.checked_mul(height).ok_or(CodeError::Image)?;
    if width < MIN_SIDE || height < MIN_SIDE || pixels > MAX_PIXELS || length != pixels {
        return Err(CodeError::Image);
    }
    Ok(())
}
