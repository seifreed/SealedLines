// Monta la página autocontenida: plantilla, estilos y guion en un solo archivo, con una política
// de contenido que solo admite ese estilo y ese guion, identificados por su resumen.
import { sha256 } from "../lib/hash.mjs";

/** Huecos de la plantilla que se rellenan con una parte; el de la política va aparte. */
const SLOTS = /%(NOSCRIPT|CANNOT_RUN|STYLE|SCRIPT)%/g;
const CSP_SLOT = "%CSP%";
/** Lo que cerraría antes de tiempo el elemento que lo contiene. */
const CLOSING_SCRIPT = /<\/script/gi;
/**
 * Lo que no se puede incrustar tal cual. Además de lo que cambiaría de elemento, un retorno de
 * carro o un carácter nulo: el navegador los normaliza al leer la página y resume otro texto,
 * así que la política no admitiría el guion o el estilo que acompaña.
 */
const UNSAFE_IN_SCRIPT = /<!--|<script|[\r\0]/i;
const UNSAFE_IN_STYLE = /<\/style|<!--|[\r\0]/i;
const INLINE = {
  style: /<style>([\s\S]*?)<\/style>/,
  script: /<script>([\s\S]*?)<\/script>/,
};

/**
 * Política de contenido: nada externo, ninguna conexión y solo el estilo y el guion en línea
 * cuyos resúmenes se indican.
 * @param {string} style Contenido exacto del elemento `style`.
 * @param {string} script Contenido exacto del elemento `script`.
 * @returns {string}
 */
export const contentPolicy = (style, script) =>
  [
    "default-src 'none'",
    `script-src 'sha256-${sha256(script, "base64")}'`,
    `style-src 'sha256-${sha256(style, "base64")}'`,
    "connect-src 'none'",
    "img-src 'none'",
    "form-action 'none'",
    "base-uri 'none'",
  ].join("; ");

/**
 * Contenido de los elementos en línea de una página, tal como lo resume el navegador.
 * @param {string} html
 * @returns {{ style: string, script: string }}
 */
export function inlineContent(html) {
  const style = INLINE.style.exec(html)?.[1];
  const script = INLINE.script.exec(html)?.[1];
  if (style === undefined || script === undefined)
    throw new Error("La página debe tener un estilo y un guion en línea");
  return { style, script };
}

/**
 * Texto escrito como contenido o como valor de un atributo entre comillas dobles. El `&` va
 * primero: después se confundiría con el de las entidades ya escritas.
 * @param {string} text
 */
const escapeHtml = (text) =>
  text
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;");

/**
 * Aviso que la página lleva escrito, para cuando el guion no llega a pintar nada: un párrafo por
 * idioma, marcado con su código. Sin guion no se puede elegir idioma, así que van todos.
 * @param {readonly (readonly [language: string, text: string])[]} notes
 * @returns {string}
 */
export const languageNotes = (notes) =>
  notes
    .map(
      ([language, text]) =>
        `<p lang="${escapeHtml(language)}">${escapeHtml(text)}</p>`,
    )
    .join("\n      ");

/**
 * Partes que se incrustan en la plantilla.
 * @typedef {object} PageParts
 * @property {string} css
 * @property {string} code Guion ya empaquetado.
 * @property {string} noscript Marcado del aviso sin JavaScript (`languageNotes`).
 * @property {string} cannotRun Marcado del aviso de que el guion no ha arrancado.
 */

/**
 * Página completa a partir de la plantilla. Los saltos de línea de la plantilla y del estilo se
 * escriben siempre como `\n`: una copia de trabajo con finales de línea de Windows da los mismos
 * bytes. Cada hueco se rellena en una sola pasada, así que un hueco escrito dentro de una parte
 * queda como texto y no recibe otra.
 * @param {string} template Plantilla con los huecos de estilo, guion y avisos, y uno solo para
 *   la política.
 * @param {PageParts} parts
 * @returns {string}
 * @throws {Error} Si el guion o el estilo no se pueden incrustar tal cual, si la plantilla no
 *   tiene exactamente un hueco para la política o si no queda un estilo y un guion en línea.
 */
export function assemblePage(template, { css, code, noscript, cannotRun }) {
  const script = code.trim().replace(CLOSING_SCRIPT, "<\\/script");
  const style = css.replaceAll("\r\n", "\n").trim();
  if (UNSAFE_IN_SCRIPT.test(script) || UNSAFE_IN_STYLE.test(style))
    throw new Error("El guion o el estilo no se pueden incrustar tal cual");
  const parts = {
    NOSCRIPT: noscript,
    CANNOT_RUN: cannotRun,
    STYLE: style,
    SCRIPT: script,
  };
  /** @param {string} text */
  const filled = (text) =>
    text.replace(
      SLOTS,
      /**
       * @param {string} _slot
       * @param {keyof typeof parts} name
       */
      (_slot, name) => parts[name],
    );
  // Partir un texto da siempre al menos un trozo: el primero es lo que precede a la política.
  const [head, rest, ...more] = /** @type {[string, ...string[]]} */ (
    template.replaceAll("\r\n", "\n").split(CSP_SLOT)
  );
  if (rest === undefined || more.length > 0)
    throw new Error("La plantilla debe tener un único hueco para la política");
  const before = filled(head);
  const after = filled(rest);
  const inline = inlineContent(before + after);
  return before + contentPolicy(inline.style, inline.script) + after;
}
