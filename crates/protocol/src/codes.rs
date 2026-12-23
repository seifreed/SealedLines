//! Intercambio por códigos QR animados: los mismos bytes del archivo de
//! intercambio, troceados en tramas. Aquí no se verifica ninguna firma: lo
//! recompuesto entra después por el verificador de siempre.
use affinidi_sd_jwt::{SdHasher, Sha256Hasher};
use base64::{Engine, prelude::BASE64_STANDARD};
use serde::Serialize;
use std::fmt;

/// Versión del formato de trama. Un cambio incompatible exige otro número.
pub const FRAME_VERSION: u8 = 1;
/// Bytes del archivo que transporta cada trama, salvo la última.
pub const CHUNK: usize = 192;
/// Número máximo de tramas de un envío.
pub const MAX_FRAMES: usize = 256;
/// Tamaño máximo de un archivo que puede mostrarse como códigos.
pub const MAX_TRANSFER: usize = CHUNK * MAX_FRAMES;
/// Píxeles máximos de una imagen de cámara entregada al lector.
pub const MAX_PIXELS: usize = 1_000_000;
const MIN_SIDE: usize = 32;
const MAGIC: [u8; 2] = *b"SL";
const DIGEST: usize = 32;
/// Marca, versión, total, índice, longitud y huella.
const HEADER: usize = 2 + 1 + 2 + 2 + 4 + DIGEST;
/// Versión 11 con corrección M: 61 módulos por lado y sitio para una trama completa.
const QR_VERSION: i16 = 11;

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

/// Comprueba que un archivo de `length` bytes cabe en un envío por códigos.
pub fn check_size(length: usize) -> Result<(), CodeError> {
    match length {
        0 => Err(CodeError::Empty),
        n if n > MAX_TRANSFER => Err(CodeError::TooLarge),
        _ => Ok(()),
    }
}

fn digest(bytes: &[u8]) -> [u8; DIGEST] {
    let mut out = [0; DIGEST];
    out.copy_from_slice(&Sha256Hasher.hash(bytes));
    out
}

/// Trocea los bytes exactos de un archivo de intercambio en tramas v1.
pub fn split(bytes: &[u8]) -> Result<Vec<Vec<u8>>, CodeError> {
    check_size(bytes.len())?;
    let total = bytes.len().div_ceil(CHUNK);
    let digest = digest(bytes);
    Ok(bytes
        .chunks(CHUNK)
        .enumerate()
        .map(|(index, chunk)| {
            let mut frame = Vec::with_capacity(HEADER + chunk.len());
            frame.extend_from_slice(&MAGIC);
            frame.push(FRAME_VERSION);
            frame.extend_from_slice(&(total as u16).to_be_bytes());
            frame.extend_from_slice(&(index as u16).to_be_bytes());
            frame.extend_from_slice(&(bytes.len() as u32).to_be_bytes());
            frame.extend_from_slice(&digest);
            frame.extend_from_slice(chunk);
            frame
        })
        .collect())
}

/// Lo que identifica un envío: todas sus tramas lo repiten.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Transfer {
    total: usize,
    length: usize,
    digest: [u8; DIGEST],
}

fn parse(frame: &[u8]) -> Result<(Transfer, usize, &[u8]), CodeError> {
    if frame.len() < 3 || frame[..2] != MAGIC {
        return Err(CodeError::Frame);
    }
    if frame[2] != FRAME_VERSION {
        return Err(CodeError::Version);
    }
    if frame.len() <= HEADER || frame.len() > HEADER + CHUNK {
        return Err(CodeError::Frame);
    }
    let total = usize::from(u16::from_be_bytes([frame[3], frame[4]]));
    let index = usize::from(u16::from_be_bytes([frame[5], frame[6]]));
    let length = u32::from_be_bytes([frame[7], frame[8], frame[9], frame[10]]) as usize;
    let chunk = &frame[HEADER..];
    // El total y el tamaño de cada trozo se deducen de la longitud: no hay dos
    // formas de trocear el mismo archivo.
    let expected = if index + 1 == total {
        length.wrapping_sub(CHUNK * index)
    } else {
        CHUNK
    };
    if check_size(length).is_err()
        || total != length.div_ceil(CHUNK)
        || index >= total
        || chunk.len() != expected
    {
        return Err(CodeError::Frame);
    }
    let mut digest = [0; DIGEST];
    digest.copy_from_slice(&frame[11..HEADER]);
    Ok((
        Transfer {
            total,
            length,
            digest,
        },
        index,
        chunk,
    ))
}

#[derive(Debug, PartialEq, Eq)]
pub enum Progress {
    /// Faltan tramas. `received` cuenta las distintas ya leídas.
    Partial { received: usize, total: usize },
    /// Envío completo y con la huella comprobada: los bytes del archivo.
    Complete(Vec<u8>),
}

/// Recompone un envío a partir de tramas repetidas, desordenadas o con huecos.
#[derive(Default)]
pub struct Assembler {
    transfer: Option<Transfer>,
    chunks: Vec<Option<Vec<u8>>>,
    received: usize,
}
impl Assembler {
    pub fn new() -> Self {
        Self::default()
    }
    /// Tramas distintas leídas y total anunciado (cero antes de la primera).
    pub fn progress(&self) -> (usize, usize) {
        (self.received, self.transfer.map_or(0, |t| t.total))
    }
    /// Incorpora una trama. Un rechazo no altera lo ya leído, salvo la huella
    /// que no coincide: entonces se descarta todo y la lectura vuelve a empezar.
    pub fn push(&mut self, frame: &[u8]) -> Result<Progress, CodeError> {
        let (transfer, index, chunk) = parse(frame)?;
        match self.transfer {
            None => {
                self.transfer = Some(transfer);
                self.chunks = vec![None; transfer.total];
            }
            Some(current) if current != transfer => return Err(CodeError::Foreign),
            Some(_) => {}
        }
        if self.chunks[index].is_none() {
            self.chunks[index] = Some(chunk.to_vec());
            self.received += 1;
        }
        if self.received < transfer.total {
            return Ok(Progress::Partial {
                received: self.received,
                total: transfer.total,
            });
        }
        let bytes: Vec<u8> = std::mem::take(&mut self.chunks)
            .into_iter()
            .flatten()
            .flatten()
            .collect();
        *self = Self::default();
        if bytes.len() != transfer.length || digest(&bytes) != transfer.digest {
            return Err(CodeError::Digest);
        }
        Ok(Progress::Complete(bytes))
    }
}

/// Matriz de un código QR para la interfaz: `size` módulos por lado y los
/// módulos por filas, un bit cada uno (el más significativo primero, 1 es
/// oscuro), en base64.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Matrix {
    pub size: usize,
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
        let mut packed = vec![0u8; (size * size).div_ceil(8)];
        for (i, color) in code.to_colors().into_iter().enumerate() {
            if color == qrcode::Color::Dark {
                packed[i / 8] |= 0x80 >> (i % 8);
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
    split(bytes)?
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
        let mut image =
            rqrr::PreparedImage::prepare_from_greyscale(width, height, |x, y| luma[y * width + x]);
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

#[cfg(test)]
mod tests;
