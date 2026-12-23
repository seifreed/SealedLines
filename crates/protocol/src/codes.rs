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
mod tests {
    use super::*;

    /// Bytes sintéticos deterministas, sin relación con ninguna conversación.
    fn sample(length: usize) -> Vec<u8> {
        (0..length)
            .map(|i| (i * 31 + i / 7 + 11) as u8)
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
    /// Dibuja la matriz como la vería una cámara: fondo claro, margen y escala.
    fn render(matrix: &Matrix, scale: usize, margin: usize) -> (usize, usize, Vec<u8>) {
        let packed = BASE64_STANDARD.decode(&matrix.modules).unwrap();
        let side = matrix.size * scale + 2 * margin;
        let mut luma = vec![235u8; side * side];
        for y in 0..matrix.size {
            for x in 0..matrix.size {
                let i = y * matrix.size + x;
                if packed[i / 8] & (0x80 >> (i % 8)) != 0 {
                    for dy in 0..scale {
                        for dx in 0..scale {
                            luma[(margin + y * scale + dy) * side + margin + x * scale + dx] = 20;
                        }
                    }
                }
            }
        }
        (side, side, luma)
    }

    #[test]
    fn qr01_round_trip_keeps_exact_bytes_at_every_boundary() {
        for length in [
            1,
            CHUNK - 1,
            CHUNK,
            CHUNK + 1,
            5 * CHUNK,
            1363,
            MAX_TRANSFER,
        ] {
            let bytes = sample(length);
            let frames = split(&bytes).unwrap();
            assert_eq!(frames.len(), length.div_ceil(CHUNK));
            assert!(frames.iter().all(|f| f.len() <= HEADER + CHUNK));
            let mut assembler = Assembler::new();
            assert_eq!(complete(&mut assembler, &frames), Some(bytes), "{length}");
            // Tras completar, el lector queda limpio para otro envío.
            assert_eq!(assembler.progress(), (0, 0));
        }
    }

    #[test]
    fn qr02_real_exchange_files_survive_split_and_join() {
        for bytes in [
            &include_bytes!("../../../examples/interop/01-inicial.slines")[..],
            &include_bytes!("../../../examples/interop/02-pedir-contexto.slines")[..],
            &include_bytes!("../../../examples/interop/03-ampliacion.slines")[..],
        ] {
            let frames = split(bytes).unwrap();
            let mut assembler = Assembler::new();
            assert_eq!(complete(&mut assembler, &frames).as_deref(), Some(bytes));
        }
    }

    #[test]
    fn qr03_limits_reject_empty_and_oversized_transfers() {
        assert_eq!(split(&[]), Err(CodeError::Empty));
        assert_eq!(split(&sample(MAX_TRANSFER + 1)), Err(CodeError::TooLarge));
        assert_eq!(check_size(MAX_TRANSFER), Ok(()));
        assert_eq!(MAX_TRANSFER, 49_152);
        assert_eq!(split(&sample(MAX_TRANSFER)).unwrap().len(), MAX_FRAMES);
    }

    #[test]
    fn qr04_duplicates_disorder_and_losses_are_tolerated() {
        let bytes = sample(7 * CHUNK + 40);
        let frames = split(&bytes).unwrap();
        let mut assembler = Assembler::new();
        // Primera vuelta del ciclo: desordenada, con repeticiones y dos pérdidas.
        for index in [5, 5, 2, 7, 0, 2, 2, 6, 5] {
            let progress = assembler.push(&frames[index]).unwrap();
            assert!(matches!(progress, Progress::Partial { total: 8, .. }));
        }
        assert_eq!(assembler.progress(), (5, 8));
        // Segunda vuelta: el emisor sigue en bucle y aparecen las que faltaban.
        assert_eq!(
            assembler.push(&frames[1]).unwrap(),
            Progress::Partial {
                received: 6,
                total: 8
            }
        );
        assert_eq!(
            assembler.push(&frames[4]).unwrap(),
            Progress::Partial {
                received: 7,
                total: 8
            }
        );
        assert_eq!(
            assembler.push(&frames[3]).unwrap(),
            Progress::Complete(bytes)
        );
    }

    #[test]
    fn qr05_frames_of_another_transfer_are_rejected_without_losing_progress() {
        let first = sample(3 * CHUNK);
        let mut second = first.clone();
        second[100] ^= 1;
        let (a, b) = (split(&first).unwrap(), split(&second).unwrap());
        let mut assembler = Assembler::new();
        assembler.push(&a[0]).unwrap();
        // Mismo tamaño y mismo número de tramas: solo cambia la huella.
        for foreign in &b {
            assert_eq!(assembler.push(foreign), Err(CodeError::Foreign));
        }
        // Otro tamaño.
        assert_eq!(
            assembler.push(&split(&sample(10)).unwrap()[0]),
            Err(CodeError::Foreign)
        );
        assert_eq!(assembler.progress(), (1, 3));
        assembler.push(&a[2]).unwrap();
        assert_eq!(
            assembler.push(&a[1]).unwrap(),
            Progress::Complete(first.clone())
        );
        // Un lector nuevo acepta el segundo envío completo.
        assert_eq!(complete(&mut Assembler::new(), &b), Some(second));
    }

    #[test]
    fn qr06_unknown_version_and_malformed_frames_have_stable_codes() {
        let frames = split(&sample(2 * CHUNK + 5)).unwrap();
        let mut assembler = Assembler::new();
        let mut future = frames[0].clone();
        future[2] = FRAME_VERSION + 1;
        assert_eq!(assembler.push(&future), Err(CodeError::Version));
        assert_eq!(CodeError::Version.code(), "QR_VERSION");
        let edit = |index: usize, change: &dyn Fn(&mut Vec<u8>)| {
            let mut frame = frames[index].clone();
            change(&mut frame);
            frame
        };
        let malformed = [
            Vec::new(),
            b"SL".to_vec(),
            b"https://example.invalid/".to_vec(),
            // Otra marca.
            edit(0, &|f| f[0] = b'X'),
            // Solo cabecera, sin trozo.
            edit(0, &|f| f.truncate(HEADER)),
            // Trozo intermedio más corto o más largo de lo debido.
            edit(0, &|f| f.truncate(HEADER + CHUNK - 1)),
            edit(0, &|f| f.push(0)),
            // Último trozo con un byte de más.
            edit(2, &|f| f.push(0)),
            // Índice fuera del total.
            edit(0, &|f| f[6] = 3),
            // Total que no corresponde a la longitud.
            edit(0, &|f| f[4] = 4),
            // Total cero y longitud cero.
            edit(0, &|f| f[4] = 0),
            edit(0, &|f| f[7..11].copy_from_slice(&[0; 4])),
            // Longitud por encima del máximo.
            edit(0, &|f| f[7..11].copy_from_slice(&u32::MAX.to_be_bytes())),
            edit(0, &|f| {
                f[3..5].copy_from_slice(&257u16.to_be_bytes());
                f[7..11].copy_from_slice(&((MAX_TRANSFER + 1) as u32).to_be_bytes());
            }),
        ];
        for frame in &malformed {
            assert_eq!(assembler.push(frame), Err(CodeError::Frame), "{frame:?}");
        }
        assert_eq!(assembler.progress(), (0, 0));
        assert_eq!(
            complete(&mut assembler, &frames),
            Some(sample(2 * CHUNK + 5))
        );
    }

    #[test]
    fn qr07_corruption_is_caught_by_the_digest_and_restarts_the_reading() {
        let bytes = sample(3 * CHUNK);
        let frames = split(&bytes).unwrap();
        // Un trozo alterado conservando la cabecera y la huella anunciada.
        let mut corrupt = frames[1].clone();
        corrupt[HEADER + 10] ^= 0x40;
        let mut assembler = Assembler::new();
        assembler.push(&frames[0]).unwrap();
        assembler.push(&corrupt).unwrap();
        // La trama correcta repetida no sustituye a la ya guardada.
        assembler.push(&frames[1]).unwrap();
        assert_eq!(assembler.push(&frames[2]), Err(CodeError::Digest));
        assert_eq!(assembler.progress(), (0, 0));
        // La huella alterada identifica otro envío.
        let mut forged = frames[1].clone();
        forged[HEADER - 1] ^= 1;
        assembler.push(&frames[0]).unwrap();
        assert_eq!(assembler.push(&forged), Err(CodeError::Foreign));
        // Con el ciclo siguiente la lectura se completa.
        assert_eq!(complete(&mut assembler, &frames[1..]), Some(bytes));
    }

    #[test]
    fn qr08_every_frame_becomes_a_code_that_the_reader_decodes() {
        let bytes = include_bytes!("../../../examples/interop/01-inicial.slines");
        let frames = split(bytes).unwrap();
        let codes = matrices(bytes).unwrap();
        assert_eq!(codes.len(), frames.len());
        let mut assembler = Assembler::new();
        let mut done = None;
        // Orden inverso: el lector puede empezar en cualquier punto del ciclo.
        for (matrix, frame) in codes.iter().zip(&frames).rev() {
            assert_eq!(matrix.size, 61);
            let (width, height, luma) = render(matrix, 4, 24);
            let read = read_image(width, height, &luma).unwrap();
            assert_eq!(read, std::slice::from_ref(frame));
            if let Progress::Complete(bytes) = assembler.push(&read[0]).unwrap() {
                done = Some(bytes);
            }
        }
        assert_eq!(done.as_deref(), Some(&bytes[..]));
    }

    #[test]
    fn qr09_full_size_frames_and_other_scales_decode() {
        // Trama completa con todos los valores de byte posibles.
        let bytes: Vec<u8> = (0..=255u8).cycle().take(CHUNK * 2).collect();
        let frames = split(&bytes).unwrap();
        let codes = matrices(&bytes).unwrap();
        for scale in [3, 5, 8] {
            let (width, height, luma) = render(&codes[0], scale, 4 * scale);
            assert_eq!(
                read_image(width, height, &luma).unwrap(),
                std::slice::from_ref(&frames[0]),
                "escala {scale}"
            );
        }
    }

    #[test]
    fn qr10_images_without_codes_or_with_invalid_shape() {
        let blank = vec![200u8; 320 * 240];
        assert_eq!(read_image(320, 240, &blank), Ok(Vec::new()));
        let noise: Vec<u8> = (0..320 * 240).map(|i| (i * 7919 % 251) as u8).collect();
        for payload in read_image(320, 240, &noise).unwrap() {
            assert!(Assembler::new().push(&payload).is_err());
        }
        assert_eq!(read_image(320, 240, &blank[1..]), Err(CodeError::Image));
        assert_eq!(read_image(0, 0, &[]), Err(CodeError::Image));
        assert_eq!(read_image(16, 16, &[0; 256]), Err(CodeError::Image));
        assert_eq!(
            read_image(usize::MAX, 2, &blank),
            Err(CodeError::Image),
            "desbordamiento"
        );
        let large = vec![0u8; MAX_PIXELS + 1000];
        assert_eq!(
            read_image(1000, 1001, &large[..1000 * 1001]),
            Err(CodeError::Image)
        );
    }

    #[test]
    fn qr11_a_foreign_code_is_read_but_never_accepted_as_a_frame() {
        let code = qrcode::QrCode::new(b"https://example.invalid/otro").unwrap();
        let size = code.width();
        let mut packed = vec![0u8; (size * size).div_ceil(8)];
        for (i, color) in code.to_colors().into_iter().enumerate() {
            if color == qrcode::Color::Dark {
                packed[i / 8] |= 0x80 >> (i % 8);
            }
        }
        let matrix = Matrix {
            size,
            modules: BASE64_STANDARD.encode(packed),
        };
        let (width, height, luma) = render(&matrix, 6, 30);
        let read = read_image(width, height, &luma).unwrap();
        assert_eq!(read, [b"https://example.invalid/otro".to_vec()]);
        assert_eq!(Assembler::new().push(&read[0]), Err(CodeError::Frame));
    }
}
