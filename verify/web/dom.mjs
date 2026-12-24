// Construcción del DOM sin HTML interpretado: todo texto entra por `textContent`.
// Texto de un archivo listo para pintarse: la misma función que usa la línea de órdenes. Los
// caracteres señalados se ven por su nombre `U+XXXX`; se conservan saltos de línea y tabuladores.
export { shown as safeText } from "../display.mjs";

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
