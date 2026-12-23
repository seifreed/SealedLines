//! Códigos QR: generación con `qrcode` y lectura de imágenes con `rqrr`.
use super::{CodeError, frame};
use base64::{Engine, prelude::BASE64_STANDARD};
use serde::Serialize;

/// Píxeles máximos de una imagen de cámara entregada al lector.
pub const MAX_PIXELS: usize = 1_000_000;
/// Lado mínimo, en píxeles, de una imagen en la que cabe un código.
const MIN_SIDE: usize = 32;
/// Versión 11 con corrección M: 61 módulos por lado y sitio para una trama completa.
const QR_VERSION: i16 = 11;
/// Módulos que se empaquetan en cada byte de la matriz.
const MODULES_PER_BYTE: usize = 8;
/// Bit del primer módulo de cada byte: el más significativo.
const FIRST_MODULE: u8 = 0x80;

/// Matriz de un código QR para la interfaz: `size` módulos por lado y los
/// módulos por filas, un bit cada uno (el más significativo primero, 1 es
/// oscuro), en base64.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Matrix {
    /// Módulos por lado.
    pub size: usize,
    /// Módulos por filas, un bit cada uno, en base64.
    pub modules: String,
}
impl Matrix {
    fn from_frame(frame: &[u8]) -> Result<Self, CodeError> {
        let code = qrcode::QrCode::with_version(
            frame,
            qrcode::Version::Normal(QR_VERSION),
            qrcode::EcLevel::M,
        )
        .map_err(|_| CodeError::TooLarge)?;
        let size = code.width();
        let mut packed = vec![0u8; (size * size).div_ceil(MODULES_PER_BYTE)];
        for (i, color) in code.to_colors().into_iter().enumerate() {
            if color == qrcode::Color::Dark
                && let Some(byte) = packed.get_mut(i / MODULES_PER_BYTE)
            {
                *byte |= FIRST_MODULE >> (i % MODULES_PER_BYTE);
            }
        }
        Ok(Self {
            size,
            modules: BASE64_STANDARD.encode(packed),
        })
    }
}

/// Un código QR por trama, en el orden del envío.
pub fn matrices(bytes: &[u8]) -> Result<Vec<Matrix>, CodeError> {
    frame::split(bytes)?
        .iter()
        .map(|frame| Matrix::from_frame(frame))
        .collect()
}

/// Busca códigos QR en una imagen de luminancia (un byte por píxel, por filas)
/// y devuelve su contenido en bruto. Una imagen sin códigos devuelve una lista
/// vacía. No conserva la imagen.
pub fn read_image(width: usize, height: usize, luma: &[u8]) -> Result<Vec<Vec<u8>>, CodeError> {
    let pixels = width.checked_mul(height).ok_or(CodeError::Image)?;
    if width < MIN_SIDE || height < MIN_SIDE || pixels > MAX_PIXELS || luma.len() != pixels {
        return Err(CodeError::Image);
    }
    // El decodificador recibe imágenes que no controlamos: un fallo interno
    // suyo se trata como «no hay código» y no detiene el controlador.
    std::panic::catch_unwind(|| {
        let mut image = rqrr::PreparedImage::prepare_from_greyscale(width, height, |x, y| {
            // El tamaño ya se comprobó: fuera de la imagen no hay nada oscuro.
            luma.get(y * width + x).copied().unwrap_or(u8::MAX)
        });
        image
            .detect_grids()
            .into_iter()
            .filter_map(|grid| {
                let mut content = Vec::new();
                grid.decode_to(&mut content).ok().map(|_| content)
            })
            .collect()
    })
    .map_err(|_| CodeError::Image)
}
