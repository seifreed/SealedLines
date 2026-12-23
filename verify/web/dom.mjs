// Construcción del DOM sin HTML interpretado: todo texto entra por `textContent`.
import { escapeUnsafe, escaped } from "../display.mjs";

const CONTROL = /\p{Cc}/gu;
const LAYOUT = ["\n", "\t"];

/**
 * Texto de un archivo listo para pintarse: los controles y las marcas bidireccionales se ven
 * como `\uXXXX`, igual que en la línea de órdenes; se conservan saltos de línea y tabuladores.
 * @param {string} text
 * @returns {string}
 */
export const safeText = (text) =>
  escapeUnsafe(text).replace(CONTROL, (character) =>
    LAYOUT.includes(character) ? character : escaped(character),
  );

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
   * @param {Node[]} [children]
   * @returns {HTMLElementTagNameMap[T]}
   */
  (tag, className = "", text = "", children = []) => {
    const element = doc.createElement(tag);
    if (className) element.className = className;
    if (text) element.textContent = text;
    element.append(...children);
    return element;
  };

/** @typedef {ReturnType<typeof builder>} Make */
