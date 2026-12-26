// Caracteres que alterarían lo que ve quien lee una salida, por lista cerrada (decisiones 0035 y
// 0038): controles (C0, DEL y C1, incluido el CSI de 8 bits) salvo el salto de línea y el
// tabulador, que componen el texto; los separadores de línea y de párrafo y la anotación
// interlineal; y todo punto que Unicode manda no pintar (`Default_Ignorable_Code_Point`): guion
// opcional, unión de grafemas, U+061C, rellenos de hangul, vocales jemeres inherentes, selectores
// y separador mongoles, espacios de ancho cero, marcas y controles bidireccionales, operadores
// invisibles, controles en desuso, selectores de variación, U+FEFF, controles de taquigrafía y de
// notación musical y el bloque entero de etiquetas. Quedan fuera a sabiendas U+FE0E y U+FE0F, que
// eligen la presentación de texto o de emoji del carácter anterior. La regla no mira el contexto:
// la unión de ancho cero de un emoji compuesto y las etiquetas de una bandera de subdivisión
// también se nombran. Es el mismo conjunto que señala el núcleo (`crates/protocol/src/shown.rs`);
// `contracts/shown-text.json` lo comprueba en los dos lados, punto a punto. Los rangos van
// escritos uno a uno, y no como `\p{Default_Ignorable_Code_Point}`, para que el conjunto no
// cambie con la versión de Unicode del entorno. Las marcas combinantes y los selectores van en
// clases aparte: dentro de una clase, detrás de otro carácter, se leerían como parte de él.
const MARKED =
  /(?![\n\t])\p{Cc}|[\u034f\u17b4\u17b5]|[\u180b-\u180f]|[\ufe00-\ufe0d]|[\u{e0000}-\u{e0fff}]|[\u00ad\u061c\u115f\u1160\u200b-\u200f\u2028-\u202e\u2060-\u206f\u3164\ufeff\uffa0\ufff0-\ufffb\u{1bca0}-\u{1bca3}\u{1d173}-\u{1d17a}]/gu;
const HEXADECIMAL = 16;
const CODE_DIGITS = 4;

/**
 * Nombre `U+XXXX` de un carácter: su punto de código en hexadecimal, en mayúsculas y con cuatro
 * dígitos como mínimo. Es la forma que escriben el núcleo, el escritorio y Android.
 * @param {string} character
 * @returns {string}
 */
const code = (character) =>
  // Lo que encuentra la expresión de arriba nunca es un texto vacío: tiene un primer punto.
  `U+${/** @type {number} */ (character.codePointAt(0)).toString(HEXADECIMAL).toUpperCase().padStart(CODE_DIGITS, "0")}`;

/**
 * Trozo de un texto tal como se enseña: texto corriente, o el nombre de un carácter señalado.
 * Tiene la forma de los segmentos de `contracts/shown-text.json`.
 * @typedef {{ text: string } | { code: string }} Segment
 */

/**
 * Texto de un archivo partido en trozos: cada carácter señalado va aparte, por su nombre
 * `U+XXXX`; el resto, con sus saltos de línea y tabuladores, queda igual. Quien lo pinta puede
 * así distinguir el carácter señalado de un texto que lleve escritas esas mismas letras.
 * @param {string} text
 * @returns {Segment[]}
 */
export function segments(text) {
  /** @type {Segment[]} */
  const parts = [];
  let end = 0;
  for (const match of text.matchAll(MARKED)) {
    if (match.index > end) parts.push({ text: text.slice(end, match.index) });
    parts.push({ code: code(match[0]) });
    end = match.index + match[0].length;
  }
  if (end < text.length) parts.push({ text: text.slice(end) });
  return parts;
}

/**
 * Texto de un archivo tal como se enseña en una sola cadena: los trozos de {@link segments}, con
 * cada carácter señalado sustituido por su nombre. Es lo que escribe la línea de órdenes.
 * @param {string} text
 * @returns {string}
 */
export const shown = (text) =>
  segments(text)
    .map((segment) => ("code" in segment ? segment.code : segment.text))
    .join("");
