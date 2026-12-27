// Construcción del DOM sin HTML interpretado: todo texto entra como texto, nunca como marcado.
import { segments } from "../display.mjs";

// Texto de un archivo en una sola cadena, para componer una frase con él: la misma función que
// usa la línea de órdenes. Los caracteres señalados se leen por su nombre `U+XXXX`.
export { shown as safeText } from "../display.mjs";

/** Clase del elemento que pinta el nombre de un carácter señalado. */
export const MARKED_CODE = "marked-code";

/**
 * Crea elementos de un documento.
 * @param {Document} doc
 */
export const builder =
  (doc) =>
  /**
   * @template {keyof HTMLElementTagNameMap} T
   * @param {T} tag
   * @param {string} [className]
   * @param {string} [text]
   * @param {(Node | string)[]} [children] Los textos entran como nodos de texto.
   * @returns {HTMLElementTagNameMap[T]}
   */
  (tag, className = "", text = "", children = []) => {
    const element = doc.createElement(tag);
    // Una clase vacía dejaría escrito el atributo; un texto vacío no escribe nada.
    if (className) element.className = className;
    element.textContent = text;
    element.append(...children);
    return element;
  };

/** @typedef {ReturnType<typeof builder>} Make */

/**
 * Texto de un archivo listo para pintarse dentro de un elemento. Cada carácter señalado va en
 * un elemento propio, con su nombre `U+XXXX`, aislado de la dirección del texto que lo rodea y
 * con borde: un mensaje que lleve escritas las letras «U+202E» no se confunde con uno que
 * contenga ese carácter. El texto que se lee o se copia es el mismo que da la línea de órdenes.
 * @param {Make} make
 * @param {string} text
 * @returns {(HTMLElement | string)[]}
 */
export const shownParts = (make, text) =>
  segments(text).map((segment) => {
    if ("text" in segment) return segment.text;
    const mark = make("bdi", MARKED_CODE, segment.code);
    mark.dir = "ltr";
    return mark;
  });
