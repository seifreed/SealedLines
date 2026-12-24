//! Pruebas de los códigos QR. Aquí queda lo que comparten; cada tema tiene su archivo.
use super::{
    frame::{CHUNK, FRAME_VERSION, HEADER, MAX_FRAMES},
    *,
};
use crate::test_support::{TransferProgress as _, split};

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

mod frames;
mod image;
mod render;
