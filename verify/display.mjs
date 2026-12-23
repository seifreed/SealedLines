// Caracteres que alterarían lo que ve quien lee una salida: DEL, controles C1 (incluido el CSI
// de 8 bits), separadores de línea Unicode, marcas y controles bidireccionales y U+FEFF.
const UNSAFE =
  /[\u007f-\u009f\u061c\u200e\u200f\u2028-\u202e\u2066-\u2069\ufeff]/g;
const HEXADECIMAL = 16;
const ESCAPE_DIGITS = 4;

/**
 * Forma visible `\uXXXX` de un carácter.
 * @param {string} character
 * @returns {string}
 */
export const escaped = (character) =>
  `\\u${character.charCodeAt(0).toString(HEXADECIMAL).padStart(ESCAPE_DIGITS, "0")}`;

/**
 * Escapa como `\uXXXX` los caracteres que alterarían un terminal o el orden visual del texto.
 * @param {string} text
 * @returns {string}
 */
export const escapeUnsafe = (text) => text.replace(UNSAFE, escaped);
