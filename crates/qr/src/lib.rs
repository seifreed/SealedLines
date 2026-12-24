//! Adaptador de códigos QR: los dibuja con `qrcode` y los busca en una imagen
//! con `rqrr`. Implementa los puertos de códigos de `sealedlines-app`, y lo
//! usan igual el escritorio y el verificador móvil. No sabe qué lleva cada
//! código: las tramas y la regla de lectura son del dominio.
#![forbid(unsafe_code)]
use sealedlines_app::ports::{CodeDrawer, CodeReader};
use sealedlines_protocol::codes::{CodeError, Matrix};

/// Versión 11 con corrección M: 61 módulos por lado y sitio para una trama completa.
const QR_VERSION: i16 = 11;

/// Códigos QR con las bibliotecas `qrcode` y `rqrr`.
#[derive(Clone, Copy, Debug, Default)]
pub struct QrCodes;

impl CodeDrawer for QrCodes {
    fn draw(&self, frame: &[u8]) -> Result<Matrix, CodeError> {
        let code = qrcode::QrCode::with_version(
            frame,
            qrcode::Version::Normal(QR_VERSION),
            qrcode::EcLevel::M,
        )
        .map_err(|_| CodeError::TooLarge)?;
        Ok(Matrix {
            size: code.width(),
            dark: code
                .to_colors()
                .into_iter()
                .map(|color| color == qrcode::Color::Dark)
                .collect(),
        })
    }
}

impl CodeReader for QrCodes {
    fn read(&self, width: usize, height: usize, luma: &[u8]) -> Result<Vec<Vec<u8>>, CodeError> {
        unreadable_if_it_panics(|| {
            let mut image = rqrr::PreparedImage::prepare_from_greyscale(width, height, |x, y| {
                // Fuera de lo que trae la imagen no hay nada oscuro.
                y.checked_mul(width)
                    .and_then(|row| row.checked_add(x))
                    .and_then(|index| luma.get(index))
                    .copied()
                    .unwrap_or(u8::MAX)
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
    }
}

/// El decodificador recibe imágenes que no controlamos: un fallo interno suyo
/// es una imagen que no se pudo leer y no detiene a quien llama. El pánico
/// capturado sigue pasando por el aviso de pánicos del proceso, que lo anota
/// antes de que se capture (decisión 0033).
fn unreadable_if_it_panics<T>(
    decode: impl FnOnce() -> T + std::panic::UnwindSafe,
) -> Result<T, CodeError> {
    std::panic::catch_unwind(decode).map_err(|_| CodeError::Image)
}

#[cfg(test)]
mod tests {
    use super::unreadable_if_it_panics;
    use sealedlines_protocol::codes::CodeError;

    #[test]
    fn decoder_that_panics_is_an_image_that_could_not_be_read() {
        let outcome: Result<Vec<Vec<u8>>, CodeError> =
            unreadable_if_it_panics(|| panic!("fallo interno ficticio del decodificador"));
        assert_eq!(outcome, Err(CodeError::Image));
    }

    #[test]
    fn decoder_that_returns_keeps_what_it_read() {
        assert_eq!(
            unreadable_if_it_panics(|| vec![vec![7_u8]]),
            Ok(vec![vec![7]])
        );
    }
}
