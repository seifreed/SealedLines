//! Estado de lectura de un envío: qué tramas han llegado y cuándo está completo.
use super::{
    CodeError,
    frame::{self, Transfer},
    qr,
};

/// Estado de un envío por códigos tras leer una trama.
#[derive(Debug, PartialEq, Eq)]
pub enum Progress {
    /// Faltan tramas. `received` cuenta las distintas ya leídas.
    Partial {
        /// Tramas distintas ya leídas.
        received: usize,
        /// Tramas del envío.
        total: usize,
    },
    /// Envío completo y con la huella comprobada: los bytes del archivo.
    Complete(Vec<u8>),
}

/// Lo que una imagen de la cámara deja en la lectura de un envío. Es la misma
/// regla para todo el que lee con cámara: el envío completo gana a todo, y un
/// código rechazado se dice aunque otras tramas de la misma imagen sirvieran.
#[derive(Debug, PartialEq, Eq)]
pub enum Reading {
    /// La imagen no trae ningún código.
    Nothing,
    /// Tramas leídas; aún faltan.
    Partial {
        /// Tramas distintas ya leídas.
        received: usize,
        /// Tramas del envío.
        total: usize,
    },
    /// Un código de la imagen no se aceptó; es el primero que falló. El
    /// avance es el que queda: cero si la huella obligó a empezar de nuevo.
    Rejected {
        /// Motivo del rechazo.
        error: CodeError,
        /// Tramas distintas que siguen leídas.
        received: usize,
        /// Tramas del envío; cero si no hay ninguno en curso.
        total: usize,
    },
    /// Envío completo y con la huella comprobada: los bytes del archivo.
    Complete(Vec<u8>),
}

/// Recompone un envío a partir de tramas repetidas, desordenadas o con huecos.
#[derive(Default)]
pub struct Assembler {
    /// Envío en curso, fijado por la primera trama.
    transfer: Option<Transfer>,
    /// Trozo de cada trama, si ya se leyó.
    chunks: Vec<Option<Vec<u8>>>,
    /// Tramas distintas leídas.
    received: usize,
}
impl Assembler {
    /// Ensamblador vacío, sin ningún envío en curso.
    pub fn new() -> Self {
        Self::default()
    }
    /// Busca códigos en una imagen de luminancia (un byte por píxel, por
    /// filas) e incorpora sus tramas. Falla solo si la imagen no tiene una
    /// forma admitida; lo que pasa con cada código va en el resultado.
    pub fn read_image(
        &mut self,
        width: usize,
        height: usize,
        luma: &[u8],
    ) -> Result<Reading, CodeError> {
        let contents = qr::read_image(width, height, luma)?;
        if contents.is_empty() {
            return Ok(Reading::Nothing);
        }
        let mut rejected = None;
        for content in contents {
            match self.push(&content) {
                Ok(Progress::Complete(bytes)) => return Ok(Reading::Complete(bytes)),
                Ok(Progress::Partial { .. }) => {}
                Err(error) => rejected = rejected.or(Some(error)),
            }
        }
        let (received, total) = self.state();
        Ok(match rejected {
            Some(error) => Reading::Rejected {
                error,
                received,
                total,
            },
            None => Reading::Partial { received, total },
        })
    }
    /// Tramas distintas leídas y total anunciado (cero sin envío en curso).
    fn state(&self) -> (usize, usize) {
        (self.received, self.transfer.map_or(0, |t| t.total))
    }
    /// Incorpora una trama. Un rechazo no altera lo ya leído, salvo la huella
    /// que no coincide: entonces se descarta todo y la lectura vuelve a empezar.
    pub fn push(&mut self, frame: &[u8]) -> Result<Progress, CodeError> {
        let frame = frame::parse(frame)?;
        let transfer = self.adopt(frame.transfer)?;
        self.store(frame.index, frame.chunk);
        if self.received < transfer.total {
            return Ok(Progress::Partial {
                received: self.received,
                total: transfer.total,
            });
        }
        self.finish(transfer).map(Progress::Complete)
    }
    /// La primera trama fija el envío; las de otro envío se rechazan.
    fn adopt(&mut self, transfer: Transfer) -> Result<Transfer, CodeError> {
        match self.transfer {
            None => {
                self.transfer = Some(transfer);
                self.chunks = vec![None; transfer.total];
            }
            Some(current) if current != transfer => return Err(CodeError::Foreign),
            Some(_) => {}
        }
        Ok(transfer)
    }
    /// Guarda el trozo si es nuevo: una repetición no sustituye al ya leído.
    fn store(&mut self, index: usize, chunk: &[u8]) {
        if let Some(slot) = self.chunks.get_mut(index)
            && slot.is_none()
        {
            *slot = Some(chunk.to_vec());
            self.received += 1;
        }
    }
    /// Une los trozos, deja el lector limpio y comprueba la huella anunciada.
    fn finish(&mut self, transfer: Transfer) -> Result<Vec<u8>, CodeError> {
        let bytes: Vec<u8> = std::mem::take(&mut self.chunks)
            .into_iter()
            .flatten()
            .flatten()
            .collect();
        *self = Self::default();
        if bytes.len() != transfer.length || frame::digest(&bytes) != transfer.digest {
            return Err(CodeError::Digest);
        }
        Ok(bytes)
    }
}

/// Lo que las pruebas miran del ensamblador, con la característica `testing`.
#[cfg(feature = "testing")]
mod probe;
