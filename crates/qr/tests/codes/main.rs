//! Pruebas del adaptador de códigos con las bibliotecas reales. Aquí queda
//! lo que comparten; cada tema tiene su archivo.
use sealedlines_app::codes::draw;
use sealedlines_protocol::{
    codes::{CodeError, MAX_TRANSFER, Matrix},
    test_support::render,
};
use sealedlines_qr::QrCodes;

/// Bytes del archivo que lleva cada trama, salvo la última: el envío más
/// grande son 256 tramas.
const CHUNK: usize = MAX_TRANSFER / 256;

/// Bytes sintéticos deterministas, sin relación con ninguna conversación.
fn sample(length: usize) -> Vec<u8> {
    (0..length)
        .map(|i| u8::try_from((i * 31 + i / 7 + 11) % 256).unwrap_or_default())
        .collect()
}
/// Un código por trama del archivo.
fn matrices(bytes: &[u8]) -> Result<Vec<Matrix>, CodeError> {
    draw(&QrCodes, bytes)
}
/// Imagen sintética con el código de una matriz.
fn image_of(matrix: &Matrix) -> Result<(usize, usize, Vec<u8>), CodeError> {
    render(matrix, 4, 24)
}
/// Matriz de un código cualquiera, que no es una trama de SealedLines.
fn foreign_matrix() -> Result<Matrix, CodeError> {
    let code =
        qrcode::QrCode::new(b"https://example.invalid/otro").map_err(|_| CodeError::TooLarge)?;
    Ok(Matrix {
        size: code.width(),
        dark: code
            .to_colors()
            .into_iter()
            .map(|color| color == qrcode::Color::Dark)
            .collect(),
    })
}

mod images;
mod reading;
