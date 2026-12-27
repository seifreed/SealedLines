//! Límites y tamaños del formato, definidos una sola vez.
use std::time::Duration;

/// Tiempo durante el que una vista de consentimiento puede aprobarse.
pub const PREVIEW_LIFETIME: Duration = Duration::from_secs(120);

/// Sobre o entrega completos, y cualquier JWS compacto.
pub const DELIVERY_LIMIT: usize = 12 * 1024 * 1024;
/// Sobre de una petición.
pub(crate) const REQUEST_LIMIT: usize = 4096;
/// Tamaños de recibo admitidos en la versión 2: el tramo real se rellena hasta
/// el menor que lo contiene.
pub(crate) const BUCKETS: [u16; 5] = [16, 32, 64, 128, 256];
/// Archivo de conversación que acepta el importador.
pub const INPUT_LIMIT: usize = 10 * 1024 * 1024;

/// Cabecera JOSE ya decodificada.
pub(crate) const HEADER_LIMIT: usize = 1024;
/// La misma cabecera en base64url, antes de decodificarla.
pub(crate) const ENCODED_HEADER_LIMIT: usize = 1366;
// La presentación SD-JWT de una entrega (recibo y revelaciones) admite
// 8 MiB: lo dice el esquema de la entrega, en caracteres de un alfabeto de
// un byte, y ningún lector lo repite.
/// Recibo firmado.
pub(crate) const RECEIPT_LIMIT: usize = 256 * 1024;
/// Revelación de una línea.
pub(crate) const DISCLOSURE_LIMIT: usize = 32 * 1024;
/// Texto de un mensaje, en bytes.
pub const TEXT_LIMIT: usize = 8192;
/// El mismo texto escrito como cadena JSON, que es como viaja en su
/// revelación, sin contar las comillas que lo encierran: una comilla, una
/// barra inversa o un salto de línea ocupan ahí dos bytes, y cualquier otro
/// carácter de control, seis. El doble del límite del texto es justo lo que
/// ocupa uno de [`TEXT_LIMIT`] bytes hecho solo de comillas, barras o saltos:
/// este límite solo descarta mensajes con otros caracteres de control, y
/// lo que admite cabe con margen en [`DISCLOSURE_LIMIT`]. Es una
/// regla de quien emite; quien lee sigue admitiendo todo lo que cabe en una
/// revelación.
pub(crate) const ESCAPED_TEXT_LIMIT: usize = 2 * TEXT_LIMIT;
/// Mensajes de un tramo o de un recibo.
pub const LINE_LIMIT: usize = 256;

/// Versiones de formato del recibo. En la primera hay una posición por
/// mensaje; en la segunda el número de posiciones es un cubo fijo de
/// tamaños admitidos y una posición privada puede ser relleno.
pub(crate) const FIRST_FORMAT_VERSION: u8 = 1;
/// Segunda versión del recibo: tamaño fijo y relleno.
pub(crate) const PADDED_FORMAT_VERSION: u8 = 2;

/// Versión del sobre de una petición: no depende de la del recibo.
pub(crate) const REQUEST_FORMAT_VERSION: u8 = 1;

/// Resumen SHA-256: identificador de recibo y resumen de cada revelación.
pub(crate) const DIGEST_BYTES: usize = 32;
/// Coordenada de una clave pública P-256.
pub(crate) const COORDINATE_BYTES: usize = 32;
/// Firma ES256.
pub(crate) const SIGNATURE_BYTES: usize = 64;
/// Tamaño máximo de la sal de una revelación, ya descodificada. El mínimo,
/// dieciséis bytes, y este máximo los exige el esquema de la revelación sobre
/// sus caracteres (de 22 a 86): aquí solo hace de tope al descodificarla.
pub(crate) const SALT_MAX_BYTES: usize = 64;

/// Rótulo del destinatario de una emisión, en caracteres.
pub const LABEL_LIMIT: usize = 64;
/// Registros de una conversación que acepta el importador.
pub const RECORD_LIMIT: usize = 50_000;
/// Participantes de un tramo: uno por letra del alias.
pub const PARTICIPANT_LIMIT: usize = 26;
