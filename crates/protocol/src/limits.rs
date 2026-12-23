//! Límites y tamaños del formato, definidos una sola vez.

/// Sobre o entrega completos, y cualquier JWS compacto.
pub const DELIVERY_LIMIT: usize = 12 * 1024 * 1024;
/// Sobre de una petición.
pub const REQUEST_LIMIT: usize = 4096;
/// Tamaños de recibo admitidos en la versión 2: el tramo real se rellena hasta
/// el menor que lo contiene.
pub(crate) const BUCKETS: [u16; 5] = [16, 32, 64, 128, 256];
/// Archivo de conversación que acepta el importador.
pub const INPUT_LIMIT: usize = 10 * 1024 * 1024;

/// Cabecera JOSE ya decodificada.
pub(crate) const HEADER_LIMIT: usize = 1024;
/// La misma cabecera en base64url, antes de decodificarla.
pub(crate) const ENCODED_HEADER_LIMIT: usize = 1366;
/// Presentación SD-JWT de una entrega: recibo y revelaciones.
pub(crate) const PRESENTATION_LIMIT: usize = 8 * 1024 * 1024;
/// Recibo firmado.
pub(crate) const RECEIPT_LIMIT: usize = 256 * 1024;
/// Revelación de una línea.
pub(crate) const DISCLOSURE_LIMIT: usize = 32 * 1024;
/// Texto de un mensaje, en bytes.
pub const TEXT_LIMIT: usize = 8192;
/// Mensajes de un tramo o de un recibo.
pub(crate) const LINE_LIMIT: usize = 256;

/// Versiones de formato del recibo. En la primera hay una posición por
/// mensaje; en la segunda el número de posiciones es un cubo fijo de
/// [`BUCKETS`] y una posición privada puede ser relleno.
pub(crate) const FIRST_FORMAT_VERSION: u8 = 1;
pub(crate) const PADDED_FORMAT_VERSION: u8 = 2;

/// Versión del sobre de una petición: no depende de la del recibo.
pub(crate) const REQUEST_FORMAT_VERSION: u8 = 1;

/// Resumen SHA-256: identificador de recibo y resumen de cada revelación.
pub(crate) const DIGEST_BYTES: usize = 32;
/// Coordenada de una clave pública P-256.
pub(crate) const COORDINATE_BYTES: usize = 32;
/// Firma ES256.
pub(crate) const SIGNATURE_BYTES: usize = 64;
/// Sal de una revelación: mínimo exigido y máximo admitido.
pub(crate) const SALT_MIN_BYTES: usize = 16;
pub(crate) const SALT_MAX_BYTES: usize = 64;

/// Rótulo del destinatario de una emisión, en caracteres.
pub(crate) const LABEL_LIMIT: usize = 64;
/// Registros de una conversación que acepta el importador.
pub(crate) const RECORD_LIMIT: usize = 50_000;
/// Participantes de un tramo: uno por letra del alias.
pub(crate) const PARTICIPANT_LIMIT: usize = 26;
