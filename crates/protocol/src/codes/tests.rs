//! Pruebas de los códigos QR. Aquí queda lo que comparten; cada tema tiene su archivo.
use super::{
    frame::{CHUNK, FRAME_VERSION, HEADER, MAX_FRAMES},
    *,
};
use crate::test_support::{TransferProgress as _, render, split};

/// Bytes sintéticos deterministas, sin relación con ninguna conversación.
fn sample(length: usize) -> Vec<u8> {
    (0..length)
        .map(|i| u8::try_from((i * 31 + i / 7 + 11) % 256).unwrap())
        .collect::<Vec<_>>()
}
fn complete(assembler: &mut Assembler, frames: &[Vec<u8>]) -> Option<Vec<u8>> {
    let mut done = None;
    for frame in frames {
        if let Progress::Complete(bytes) = assembler.push(frame).unwrap() {
            done = Some(bytes);
        }
    }
    done
}
/// Imagen sintética con el código de una matriz.
fn image_of(matrix: &Matrix) -> (usize, usize, Vec<u8>) {
    render(matrix, 4, 24).unwrap()
}
/// Matriz de un código cualquiera, que no es una trama de SealedLines.
fn foreign_matrix() -> Matrix {
    let code = qrcode::QrCode::new(b"https://example.invalid/otro").unwrap();
    Matrix {
        size: code.width(),
        dark: code
            .to_colors()
            .into_iter()
            .map(|color| color == qrcode::Color::Dark)
            .collect(),
    }
}

mod frames;
mod images;
mod reading;
