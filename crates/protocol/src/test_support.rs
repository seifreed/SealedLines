//! Soporte compartido por las pruebas de este crate y de los que dependen de
//! él. Solo existe con la característica `testing`, que se activa desde
//! dev-dependencies: no se compila en producción.
use crate::{
    Decision, Entropy, EntropyUnavailable, Envelope, Error, FrozenLine, SourceCase, SourcePreview,
    codes::{self, CodeError, Matrix},
    document, source,
};
use serde_json::Value;
use std::time::Instant;

/// Dibuja la matriz como la vería una cámara: fondo claro, margen y escala.
/// Devuelve ancho, alto y luminancia; falla si la matriz no tiene un valor
/// por módulo.
pub fn render(
    matrix: &Matrix,
    scale: usize,
    margin: usize,
) -> Result<(usize, usize, Vec<u8>), CodeError> {
    if matrix.dark.len() != matrix.size * matrix.size {
        return Err(CodeError::Image);
    }
    let side = matrix.size * scale + 2 * margin;
    let mut luma = vec![235u8; side * side];
    for (index, _) in matrix.dark.iter().enumerate().filter(|(_, dark)| **dark) {
        let (y, x) = (index / matrix.size, index % matrix.size);
        for dy in 0..scale {
            let row = (margin + y * scale + dy) * side + margin + x * scale;
            if let Some(pixels) = luma.get_mut(row..row + scale) {
                pixels.fill(20);
            }
        }
    }
    Ok((side, side, luma))
}

/// Emite un recibo v1: una posición por mensaje, sin relleno. La aplicación
/// ya no crea expedientes así (decisión 0025), pero los guardados se siguen
/// abriendo y ampliando: de aquí salen los de las pruebas y los ejemplos
/// congelados de la v1.
pub fn issue_v1(lines: Vec<FrozenLine>, label: String) -> Result<SourceCase, Error> {
    source::legacy::issue(lines, label, &mut TestEntropy)
}

/// Otra entrega inicial del recibo de `source`, bien firmada, con esas
/// posiciones. El expediente no la emite por su vía pública: es el material
/// adverso con el que se prueba que un lector no la toma por la suya.
pub fn second_initial(source: &SourceCase, slots: &[u16]) -> Result<Vec<u8>, Error> {
    source.second_initial(slots)
}

/// Fuente de azar de las pruebas y los ejemplos: el generador criptográfico
/// del sistema, como la de producción, que vive en el adaptador.
pub struct TestEntropy;
impl Entropy for TestEntropy {
    fn fill(&mut self, bytes: &mut [u8]) -> Result<(), EntropyUnavailable> {
        use rand::rand_core::TryRng as _;
        rand::rngs::SysRng
            .try_fill_bytes(bytes)
            .map_err(|_| EntropyUnavailable)
    }
}

/// Emite un recibo v2 con el tramo tras `offset` posiciones de relleno, sin
/// azar: para comprobar el reparto en un desplazamiento concreto.
pub fn issue_v2_at(
    lines: Vec<FrozenLine>,
    label: String,
    offset: u16,
) -> Result<SourceCase, Error> {
    source::fixed::issue(lines, label, offset, &mut TestEntropy)
}

/// Versión de formato del recibo de un expediente o de una entrega. En la 2
/// el número de posiciones es un cubo fijo y una posición privada puede ser
/// relleno sin mensaje.
pub trait FormatVersion {
    /// La versión: 1 o 2.
    fn format_version(&self) -> u8;
}

/// Reparto del recibo de un expediente de emisión.
pub trait ReceiptLayout {
    /// Posición del recibo que ocupa el primer mensaje del tramo. En la v1
    /// es 1.
    fn first_position(&self) -> u16;
    /// Número de posiciones del recibo, incluido el relleno de la v2.
    fn receipt_positions(&self) -> u16;
}

/// Avance de una lectura por códigos.
pub trait TransferProgress {
    /// Tramas distintas leídas y total anunciado (cero antes de la primera).
    fn progress(&self) -> (usize, usize);
}

/// Las pruebas del dominio leen la hora del sistema; en producción la hora
/// llega por parámetro desde el puerto de reloj.
pub trait SystemTimed {
    /// [`SourceCase::preview_initial`] con la hora del sistema.
    fn preview_initial_now(&self, slots: &[u16]) -> Result<SourcePreview, Error>;
    /// [`SourceCase::preview_request`] de la petición que traen esos bytes,
    /// con la hora del sistema. Lo que no es una petición no se lee como
    /// una: es un error de formato.
    fn preview_request_now(&self, bytes: &[u8]) -> Result<SourcePreview, Error>;
    /// [`SourceCase::approve`] o [`SourceCase::deny`], según la decisión,
    /// con la hora del sistema: los bytes de la entrega firmada, o `None`
    /// si se denegó.
    fn decide_now(
        &mut self,
        preview: SourcePreview,
        decision: Decision,
    ) -> Result<Option<Vec<u8>>, Error>;
}
impl SystemTimed for SourceCase {
    fn preview_initial_now(&self, slots: &[u16]) -> Result<SourcePreview, Error> {
        self.preview_initial(slots, Instant::now())
    }
    fn preview_request_now(&self, bytes: &[u8]) -> Result<SourcePreview, Error> {
        let envelope = Envelope::read(bytes)?;
        let request = envelope.request().ok_or(Error::Format)?;
        self.preview_request(request, Instant::now())
    }
    fn decide_now(
        &mut self,
        preview: SourcePreview,
        decision: Decision,
    ) -> Result<Option<Vec<u8>>, Error> {
        let now = Instant::now();
        match decision {
            Decision::Approve { confirm_all } => self
                .approve(preview, confirm_all, now)
                .map(|issued| Some(issued.bytes)),
            Decision::Deny => self.deny(preview, now).map(|()| None),
        }
    }
}

/// Clase de documento del formato, para las pruebas que leen documentos
/// sueltos. Producción solo lee sobres, con [`crate::Envelope`].
#[derive(Clone, Copy)]
pub enum Document {
    /// Sobre de intercambio.
    Envelope,
    /// Cabecera JOSE.
    Header,
    /// Contenido firmado de una entrega.
    Delivery,
    /// Contenido firmado del recibo.
    Receipt,
    /// Revelación de una línea.
    Disclosure,
}

/// Lee un documento como JSON sin verificar ninguna firma.
pub fn read_document(document: Document, bytes: &[u8]) -> Result<Value, Error> {
    let document = match document {
        Document::Envelope => document::Document::Envelope,
        Document::Header => document::Document::Header,
        Document::Delivery => document::Document::Delivery,
        Document::Receipt => document::Document::Receipt,
        Document::Disclosure => document::Document::Disclosure,
    };
    document::read_document(document, bytes)
}

/// Separa un JWS compacto en cabecera y contenido, sin verificar su firma.
pub fn read_compact(compact: &str) -> Result<(Value, Vec<u8>), Error> {
    document::read_compact(compact)
}

/// Trocea los bytes de un archivo de intercambio en tramas de códigos.
pub fn split(bytes: &[u8]) -> Result<Vec<Vec<u8>>, CodeError> {
    codes::frame::split(bytes)
}

/// Tamaño máximo del sobre de una petición.
pub const REQUEST_LIMIT: usize = crate::limits::REQUEST_LIMIT;

/// Las tres confirmaciones de un tramo, dadas: lo que la persona marca en
/// la revisión y las pruebas dan por marcado.
pub const ALL_CONFIRMED: crate::transcript::Confirmations = crate::transcript::Confirmations {
    boundaries: true,
    participants: true,
    warnings: true,
};
