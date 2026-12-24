//! Envío por códigos: dibujar una salida como códigos para la cámara del otro
//! equipo y leer un envío imagen a imagen. Es el mismo caso de uso para el
//! escritorio y para el verificador móvil; quien dibuja y quien busca códigos
//! en una imagen son puertos.
use super::{
    LOG_TARGET,
    ports::{CodeDrawer, CodeReader},
};
pub use sealedlines_protocol::codes::Reading;
use sealedlines_protocol::codes::{self, Assembler, CodeError, Matrix};

/// Un código por trama del archivo, en el orden del envío.
pub fn draw(drawer: &dyn CodeDrawer, bytes: &[u8]) -> Result<Vec<Matrix>, CodeError> {
    codes::frames(bytes)?
        .iter()
        .map(|frame| drawer.draw(frame))
        .collect()
}

/// Lectura con cámara en curso. Solo vive en memoria y no guarda imágenes.
#[derive(Default)]
pub struct Scan {
    /// Tramas leídas hasta ahora.
    assembler: Assembler,
    /// Motivos de rechazo ya anotados: ninguno se repite en cada imagen.
    rejected: Vec<CodeError>,
}
impl Scan {
    /// Lectura sin ningún envío en curso.
    pub fn new() -> Self {
        Self::default()
    }
    /// Una imagen de luminancia de la cámara (un byte por píxel, por filas):
    /// busca códigos e incorpora sus tramas al envío. Falla solo si la imagen
    /// no tiene una forma admitida o no se pudo leer; lo que pasa con cada
    /// código va en el resultado. Cada motivo de rechazo consta una vez por
    /// lectura, aunque la cámara lo repita en cada imagen.
    pub fn image(
        &mut self,
        reader: &dyn CodeReader,
        width: usize,
        height: usize,
        luma: &[u8],
    ) -> Result<Reading, CodeError> {
        codes::check_image(width, height, luma.len())?;
        let contents = reader.read(width, height, luma)?;
        let reading = self.assembler.read(&contents);
        if let Reading::Rejected { error, .. } = &reading {
            self.note_rejected(*error);
        }
        Ok(reading)
    }
    /// Anota una vez cada motivo de rechazo.
    fn note_rejected(&mut self, error: CodeError) {
        if self.rejected.contains(&error) {
            return;
        }
        self.rejected.push(error);
        tracing::warn!(
            target: LOG_TARGET,
            event_name = "codes.frame_rejected",
            error_code = error.code(),
            "Código leído y rechazado; la lectura continúa"
        );
    }
}
