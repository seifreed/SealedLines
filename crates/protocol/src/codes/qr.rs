//! Códigos QR: generación con `qrcode` y lectura de imágenes con `rqrr`.
use super::{CodeError, frame};

/// Píxeles máximos de una imagen de cámara entregada al lector.
pub const MAX_PIXELS: usize = 1_000_000;
/// Lado mínimo, en píxeles, de una imagen en la que cabe un código.
const MIN_SIDE: usize = 32;
/// Versión 11 con corrección M: 61 módulos por lado y sitio para una trama completa.
const QR_VERSION: i16 = 11;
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
impl Matrix {
    fn from_frame(frame: &[u8]) -> Result<Self, CodeError> {
        let code = qrcode::QrCode::with_version(
            frame,
            qrcode::Version::Normal(QR_VERSION),
            qrcode::EcLevel::M,
        )
        .map_err(|_| CodeError::TooLarge)?;
        Ok(Self {
            size: code.width(),
            dark: code
                .to_colors()
                .into_iter()
                .map(|color| color == qrcode::Color::Dark)
                .collect(),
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
