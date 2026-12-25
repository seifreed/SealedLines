//! Trama v1: cabecera fija y un trozo del archivo. El formato es un contrato
//! (`docs/INTERCAMBIO.md` §8): un cambio incompatible exige otra versión.
use super::CodeError;
use crate::limits::DIGEST_BYTES;
use affinidi_sd_jwt::{SdHasher, Sha256Hasher};

/// Versión del formato de trama. Un cambio incompatible exige otro número.
pub(super) const FRAME_VERSION: u8 = 1;
/// Bytes del archivo que transporta cada trama, salvo la última.
pub(super) const CHUNK: usize = 192;
/// Número máximo de tramas de un envío.
pub(super) const MAX_FRAMES: usize = 256;
/// Tamaño máximo de un archivo que puede mostrarse como códigos.
pub const MAX_TRANSFER: usize = CHUNK * MAX_FRAMES;

const MAGIC: [u8; 2] = *b"SL";
/// Posición de cada campo de la cabecera, todos en orden de red.
const VERSION_AT: usize = MAGIC.len();
const TOTAL_AT: usize = VERSION_AT + size_of::<u8>();
const INDEX_AT: usize = TOTAL_AT + size_of::<u16>();
const LENGTH_AT: usize = INDEX_AT + size_of::<u16>();
const DIGEST_AT: usize = LENGTH_AT + size_of::<u32>();
/// Marca, versión, total, índice, longitud y huella.
pub(super) const HEADER: usize = DIGEST_AT + DIGEST_BYTES;

pub(super) type Digest = [u8; DIGEST_BYTES];

/// Lo que identifica un envío: todas sus tramas lo repiten.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Transfer {
    pub(super) total: usize,
    pub(super) length: usize,
    pub(super) digest: Digest,
}

/// Una trama ya validada: su envío, su posición y su trozo.
pub(super) struct Frame<'a> {
    pub(super) transfer: Transfer,
    pub(super) index: usize,
    pub(super) chunk: &'a [u8],
}

/// Comprueba que un archivo de `length` bytes cabe en un envío por códigos.
pub fn check_size(length: usize) -> Result<(), CodeError> {
    match length {
        0 => Err(CodeError::Empty),
        n if n > MAX_TRANSFER => Err(CodeError::TooLarge),
        _ => Ok(()),
    }
}

pub(super) fn digest(bytes: &[u8]) -> Digest {
    let mut out = Digest::default();
    out.copy_from_slice(&Sha256Hasher.hash(bytes));
    out
}

/// Trocea los bytes exactos de un archivo de intercambio en tramas v1, en el
/// orden del envío: el contenido de cada código.
pub fn split(bytes: &[u8]) -> Result<Vec<Vec<u8>>, CodeError> {
    check_size(bytes.len())?;
    // `check_size` ya garantiza que los tres valores caben en sus campos.
    let total = u16::try_from(bytes.len().div_ceil(CHUNK)).map_err(|_| CodeError::TooLarge)?;
    let length = u32::try_from(bytes.len()).map_err(|_| CodeError::TooLarge)?;
    let digest = digest(bytes);
    Ok((0..total)
        .zip(bytes.chunks(CHUNK))
        .map(|(index, chunk)| build(total, index, length, &digest, chunk))
        .collect())
}

fn build(total: u16, index: u16, length: u32, digest: &Digest, chunk: &[u8]) -> Vec<u8> {
    let mut frame = Vec::with_capacity(HEADER + chunk.len());
    frame.extend_from_slice(&MAGIC);
    frame.push(FRAME_VERSION);
    frame.extend_from_slice(&total.to_be_bytes());
    frame.extend_from_slice(&index.to_be_bytes());
    frame.extend_from_slice(&length.to_be_bytes());
    frame.extend_from_slice(digest);
    frame.extend_from_slice(chunk);
    frame
}

/// Campo de tamaño fijo de la cabecera.
fn field<const N: usize>(frame: &[u8], at: usize) -> Result<[u8; N], CodeError> {
    frame
        .get(at..at + N)
        .and_then(|bytes| bytes.try_into().ok())
        .ok_or(CodeError::Frame)
}

/// Valida una trama leída: marca, versión, tamaño y coherencia de sus campos.
pub(super) fn parse(frame: &[u8]) -> Result<Frame<'_>, CodeError> {
    let Some(version) = frame.strip_prefix(&MAGIC).and_then(<[u8]>::first) else {
        return Err(CodeError::Frame);
    };
    if *version != FRAME_VERSION {
        return Err(CodeError::Version);
    }
    // Un trozo vacío o desmedido no necesita su propia comprobación:
    // `coherent` solo admite el tamaño exacto que le toca a esa trama.
    let chunk = frame.get(HEADER..).unwrap_or_default();
    let total = usize::from(u16::from_be_bytes(field(frame, TOTAL_AT)?));
    let index = usize::from(u16::from_be_bytes(field(frame, INDEX_AT)?));
    let length = usize::try_from(u32::from_be_bytes(field(frame, LENGTH_AT)?))
        .map_err(|_| CodeError::Frame)?;
    if !coherent(total, index, length, chunk.len()) {
        return Err(CodeError::Frame);
    }
    Ok(Frame {
        transfer: Transfer {
            total,
            length,
            digest: field(frame, DIGEST_AT)?,
        },
        index,
        chunk,
    })
}

/// El total y el tamaño de cada trozo se deducen de la longitud: no hay dos
/// formas de trocear el mismo archivo.
fn coherent(total: usize, index: usize, length: usize, chunk: usize) -> bool {
    let expected = if index + 1 == total {
        length.wrapping_sub(CHUNK * index)
    } else {
        CHUNK
    };
    check_size(length).is_ok()
        && total == length.div_ceil(CHUNK)
        && index < total
        && chunk == expected
}
