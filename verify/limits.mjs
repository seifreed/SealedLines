// Única fuente de los límites y tamaños del verificador. Los contratos de `schemas/` repiten
// algunos (longitudes de campos); aquí se nombran los que el código comprueba por sí mismo.

const KIB = 1024;
const MIB = 1024 * KIB;

/**
 * Caracteres base64url sin relleno que ocupan `bytes` octetos.
 * @param {number} bytes
 * @returns {number}
 */
const base64UrlLength = (bytes) => Math.ceil((bytes * 4) / 3);

/** Tamaño máximo de un archivo de intercambio y de cualquier contenido firmado. */
export const MAX_FILE = 12 * MIB;
/** Tamaño máximo de un sobre de petición. */
export const MAX_REQUEST_BYTES = 4 * KIB;
/**
 * Listas y objetos anidados que se admiten en un documento JSON. Es el mismo límite que aplica
 * el núcleo Rust al leer (`crates/protocol/src/document/strict.rs`).
 */
export const MAX_JSON_DEPTH = 12;
/** Marca de orden de bytes de UTF-8, que ningún documento puede llevar. */
export const UTF8_BOM = Object.freeze([0xef, 0xbb, 0xbf]);

/** Cabecera protegida de una JWS: texto base64url y bytes descodificados. */
export const MAX_HEADER_BASE64URL = 1400;
export const MAX_HEADER_BYTES = KIB;
/** Firma ES256 en formato IEEE P1363: dos enteros de 32 bytes. */
export const SIGNATURE_BYTES = 64;
export const SIGNATURE_BASE64URL = base64UrlLength(SIGNATURE_BYTES);
/** Coordenada de un punto P-256. */
export const COORDINATE_BYTES = 32;
export const COORDINATE_BASE64URL = base64UrlLength(COORDINATE_BYTES);
/** Resumen SHA-256 de una revelación. */
export const DIGEST_BYTES = 32;
export const DIGEST_BASE64URL = base64UrlLength(DIGEST_BYTES);

/** Presentación SD-JWT completa (recibo y revelaciones) y recibo firmado. */
export const MAX_PRESENTATION_BYTES = 8 * MIB;
export const MAX_RECEIPT_BYTES = 256 * KIB;
/** Declaraciones fijas del recibo además de las posiciones: `v`, `iss`, `n` y `_sd_alg`. */
export const RECEIPT_FIXED_CLAIMS = 4;
/** Dígitos del nombre de una posición: `m001` … `m256`. */
export const POSITION_DIGITS = 3;

/** Revelación codificada, su sal y el texto del mensaje que revela. */
export const MAX_DISCLOSURE_BASE64URL = 32 * KIB;
export const MIN_SALT_BYTES = 16;
export const MAX_SALT_BYTES = 64;
export const MAX_SALT_BASE64URL = base64UrlLength(MAX_SALT_BYTES);
export const MAX_TEXT_BYTES = 8 * KIB;
