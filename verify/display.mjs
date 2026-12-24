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
  `U+${(character.codePointAt(0) ?? 0).toString(HEXADECIMAL).toUpperCase().padStart(CODE_DIGITS, "0")}`;

/**
 * Texto de un archivo tal como se enseña: cada carácter señalado se sustituye por su nombre
 * `U+XXXX`; el resto, con sus saltos de línea y tabuladores, queda igual. La línea de órdenes y
 * la página usan esta misma función.
 * @param {string} text
 * @returns {string}
 */
export const shown = (text) => text.replace(MARKED, code);
