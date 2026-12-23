//! Códigos QR tal como los recibe la interfaz. El dominio entrega los
//! módulos; aquí se decide su forma en el contrato IPC.
use base64::{Engine, prelude::BASE64_STANDARD};
use sealedlines_protocol::codes::Matrix;
use serde::Serialize;

/// Módulos que se empaquetan en cada byte.
const MODULES_PER_BYTE: usize = 8;
/// Bit del primer módulo de cada byte: el más significativo.
const FIRST_MODULE: u8 = 0x80;

/// Matriz de un código QR para la interfaz: `size` módulos por lado y los
/// módulos por filas, un bit cada uno (el más significativo primero, 1 es
/// oscuro), en base64.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct CodeMatrix {
    /// Módulos por lado.
    pub size: usize,
    /// Módulos por filas, un bit cada uno, en base64.
    pub modules: String,
}
impl From<&Matrix> for CodeMatrix {
    fn from(matrix: &Matrix) -> Self {
        let mut packed = vec![0u8; matrix.dark.len().div_ceil(MODULES_PER_BYTE)];
        for (index, _) in matrix.dark.iter().enumerate().filter(|(_, dark)| **dark) {
            if let Some(byte) = packed.get_mut(index / MODULES_PER_BYTE) {
                *byte |= FIRST_MODULE >> (index % MODULES_PER_BYTE);
            }
        }
        Self {
            size: matrix.size,
            modules: BASE64_STANDARD.encode(packed),
        }
    }
}
