//! Nombres del formato que comparten quien emite y quien verifica, definidos
//! una sola vez: tipos JOSE, declaraciones del recibo, separadores de lo
//! firmado y elementos de una revelación.
use serde_json::Value;

/// Tipo JOSE (`typ`) del recibo firmado.
pub(crate) const RECEIPT_TYPE: &str = "sealedlines+sd-jwt";
/// Tipo JOSE (`typ`) de una entrega firmada.
pub(crate) const DELIVERY_TYPE: &str = "sealedlines-delivery+jwt";

/// Letra con la que empieza la declaración del recibo que guarda una posición.
const CLAIM_PREFIX: char = 'm';

/// Nombre de la declaración del recibo que guarda una posición.
pub(crate) fn claim_name(position: u16) -> String {
    format!("{CLAIM_PREFIX}{position:03}")
}

/// Posición que guarda una declaración del recibo; `None` si el nombre no es
/// el de una posición.
pub(crate) fn claim_position(name: &str) -> Option<u16> {
    name.strip_prefix(CLAIM_PREFIX)?.parse().ok()
}

/// Posición de un recibo escrita como número JSON. El esquema ya la acota;
/// lo que no quepa no es una posición.
pub(crate) fn position(value: &Value) -> Option<u16> {
    value.as_u64().and_then(|number| u16::try_from(number).ok())
}

/// Lista de posiciones escrita como lista JSON; `None` si algún elemento no
/// es una posición.
pub(crate) fn positions(value: &Value) -> Option<Vec<u16>> {
    value.as_array()?.iter().map(position).collect()
}

/// Versión de formato escrita como número JSON.
pub(crate) fn version(value: &Value) -> Option<u8> {
    value.as_u64().and_then(|number| u8::try_from(number).ok())
}

/// Declaración con la versión de formato, en sobres, entregas y recibos.
pub(crate) const VERSION: &str = "v";
/// Declaración del recibo con su número de posiciones.
pub(crate) const RECEIPT_TOTAL: &str = "n";
/// Declaración del recibo con su emisor.
pub(crate) const RECEIPT_ISSUER: &str = "iss";
/// Campos del mensaje dentro de una revelación.
pub(crate) const LINE_ALIAS: &str = "alias";
pub(crate) const LINE_TEXT: &str = "text";

/// Versión de formato que declara un sobre, una entrega o un recibo.
pub(crate) fn declared_version(document: &Value) -> Option<u8> {
    document.get(VERSION).and_then(version)
}

/// Número de posiciones que declara un recibo.
pub(crate) fn receipt_total(receipt: &Value) -> Option<u16> {
    receipt.get(RECEIPT_TOTAL).and_then(position)
}

/// Alias y texto del mensaje de una revelación.
pub(crate) fn line(value: &Value) -> Option<(&str, &str)> {
    Some((
        value.get(LINE_ALIAS)?.as_str()?,
        value.get(LINE_TEXT)?.as_str()?,
    ))
}

/// Cabecera JOSE con el tipo del documento firmado.
pub(crate) const TYPE_HEADER: &str = "typ";

/// Separador de los segmentos de un JWS compacto: cabecera, contenido y firma.
pub(crate) const COMPACT_SEPARATOR: char = '.';
/// Separador entre el recibo y cada revelación de una presentación SD-JWT.
pub(crate) const PRESENTATION_SEPARATOR: char = '~';

/// Recibo firmado de una presentación SD-JWT: lo que precede a la primera
/// revelación. Una presentación sin revelaciones es solo su recibo.
pub(crate) fn presentation_receipt(presentation: &str) -> &str {
    presentation
        .split_once(PRESENTATION_SEPARATOR)
        .map_or(presentation, |(receipt, _)| receipt)
}

/// Revelaciones de una presentación SD-JWT, tal como viajan y en su orden:
/// lo que sigue al recibo, cada una cerrada por su separador.
pub(crate) fn presentation_disclosures(presentation: &str) -> impl Iterator<Item = &str> {
    presentation
        .split(PRESENTATION_SEPARATOR)
        .skip(1)
        .filter(|disclosure| !disclosure.is_empty())
}

/// Elementos de una revelación (RFC 9901): la sal, el nombre de la
/// declaración y el mensaje.
pub(crate) const DISCLOSURE_SALT: usize = 0;
pub(crate) const DISCLOSURE_NAME: usize = 1;
pub(crate) const DISCLOSURE_LINE: usize = 2;
