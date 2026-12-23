// Monta la página autocontenida: plantilla, estilos y guion en un solo archivo, con una política
// de contenido que solo admite ese estilo y ese guion, identificados por su resumen.
import { sha256 } from "../lib/hash.mjs";

const STYLE_SLOT = "%STYLE%";
const SCRIPT_SLOT = "%SCRIPT%";
const CSP_SLOT = "%CSP%";
/** Lo que cerraría antes de tiempo el elemento que lo contiene. */
const CLOSING_SCRIPT = /<\/script/gi;
const UNSAFE_IN_SCRIPT = /<!--|<script/i;
const UNSAFE_IN_STYLE = /<\/style|<!--/i;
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
 * Página completa a partir de la plantilla.
 * @param {string} template Plantilla con los huecos de estilo, guion y política.
 * @param {string} css
 * @param {string} code Guion ya empaquetado.
 * @returns {string}
 */
export function assemblePage(template, css, code) {
  const script = code.trim().replace(CLOSING_SCRIPT, "<\\/script");
  if (UNSAFE_IN_SCRIPT.test(script) || UNSAFE_IN_STYLE.test(css))
    throw new Error("El guion o el estilo no se pueden incrustar tal cual");
  // Las sustituciones son funciones: el guion puede contener `$&` y similares.
  const page = template
    .replaceAll("\r\n", "\n")
    .replace(STYLE_SLOT, () => css.replaceAll("\r\n", "\n").trim())
    .replace(SCRIPT_SLOT, () => script);
  const inline = inlineContent(page);
  return page.replace(CSP_SLOT, () =>
    contentPolicy(inline.style, inline.script),
  );
}
