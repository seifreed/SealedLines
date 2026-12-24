// Caracteres que alterarían lo que ve quien lee una salida: controles (C0, DEL y C1, incluido el
// CSI de 8 bits) salvo el salto de línea y el tabulador, que componen el texto; U+061C; espacios
// de ancho cero y marcas bidireccionales; separadores de línea Unicode y controles
// bidireccionales; operadores invisibles y U+FEFF. Es el mismo conjunto que señala el núcleo
// (`crates/protocol/src/shown.rs`); `contracts/shown-text.json` lo comprueba en los dos lados.
const MARKED =
  /(?![\n\t])\p{Cc}|[\u061c\u200b-\u200f\u2028-\u202e\u2060-\u2069\ufeff]/gu;
const HEXADECIMAL = 16;
const CODE_DIGITS = 4;

/**
 * Nombre `U+XXXX` de un carácter: su punto de código en hexadecimal, en mayúsculas y con cuatro
 * dígitos como mínimo. Es la forma que escriben el núcleo, el escritorio y Android.
 * @param {string} character
 * @returns {string}
 */
const code = (character) =>
  `U+${(character.codePointAt(0) ?? 0).toString(HEXADECIMAL).toUpperCase().padStart(CODE_DIGITS, "0")}`;

/**
 * Texto de un archivo tal como se enseña: cada carácter señalado se sustituye por su nombre
 * `U+XXXX`; el resto, con sus saltos de línea y tabuladores, queda igual. La línea de órdenes y
 * la página usan esta misma función.
 * @param {string} text
 * @returns {string}
 */
export const shown = (text) => text.replace(MARKED, code);
