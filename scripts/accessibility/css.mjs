// Lectura de las hojas de estilos: importaciones, reglas, condiciones (`@media`) y colores.
// Entiende el CSS que escribe el proyecto y falla ante lo que no entiende, en lugar de medir
// de menos.
import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { dirname, join } from "node:path";

/**
 * Declaraciones de cada selector, concatenadas en el orden de la cascada.
 * @typedef {Map<string, string>} Rules
 */

/**
 * Hoja de estilos ya separada: las reglas que valen siempre y las de cada condición.
 * @typedef {object} Sheet
 * @property {Rules} base Reglas fuera de cualquier condición.
 * @property {Map<string, Rules>} conditional Reglas de cada regla-arroba (`@media (…)`).
 */

const IMPORT = /@import\s+"(\.[^"]+)"\s*;/g;
const COMMENT = /\/\*[\s\S]*?\*\//g;
const LITERAL = /^(?:#[0-9a-f]{3}(?:[0-9a-f]{3})?|white)$/i;
const REFERENCE = /^var\(\s*(--[\w-]+)\s*\)$/i;
// Valores que no pintan un color propio: lo hereda o no hay nada que medir.
const NOT_A_COLOR = ["inherit", "none", "transparent", "currentcolor"];
const BACKGROUND = ["background", "background-color"];

/**
 * Lee una hoja de estilos y sustituye cada `@import "./otra.css";` por el contenido de
 * ese archivo, en el mismo orden en que la cascada los aplica.
 * @param {string} path Ruta de la hoja.
 * @param {string[]} [seen] Hojas ya abiertas en esta cadena de importaciones.
 * @returns {Promise<string>} Texto de la hoja con sus importaciones relativas resueltas.
 */
export async function readStylesheet(path, seen = []) {
  assert.ok(!seen.includes(path), `Importación circular ${path}`);
  const css = (await readFile(path, "utf8")).replace(COMMENT, "");
  const parts = [];
  let end = 0;
  for (const match of css.matchAll(IMPORT)) {
    const [statement, target] = match;
    assert.ok(target, `Importación sin ruta en ${path}`);
    const imported = join(dirname(path), target);
    parts.push(css.slice(end, match.index));
    parts.push(await readStylesheet(imported, [...seen, path]));
    end = match.index + statement.length;
  }
  return parts.join("") + css.slice(end);
}

/**
 * @param {string} css
 * @param {number} open Posición de una llave de apertura.
 * @returns {number} Posición de la llave que la cierra.
 */
function closing(css, open) {
  let depth = 0;
  for (let at = open; at < css.length; at += 1) {
    if (css[at] === "{") depth += 1;
    else if (css[at] === "}" && --depth === 0) return at;
  }
  throw new assert.AssertionError({ message: "Llave sin cerrar en la hoja" });
}

/**
 * @param {Rules} rules
 * @param {string} selectors Lista de selectores separados por comas.
 * @param {string} body
 */
function add(rules, selectors, body) {
  assert.ok(!body.includes("{"), `Regla anidada en ${selectors}`);
  for (const selector of selectors.split(",")) {
    const name = selector.trim().replace(/\s+/g, " ");
    rules.set(name, (rules.get(name) ?? "") + body + ";");
  }
}

/**
 * Separa una hoja en sus reglas y en las de cada condición.
 * @param {string} source Texto de la hoja, con las importaciones ya resueltas.
 * @returns {Sheet}
 */
export function parseSheet(source) {
  const css = source.replace(COMMENT, "");
  /** @type {Sheet} */
  const sheet = { base: new Map(), conditional: new Map() };
  let at = 0;
  for (let open = css.indexOf("{"); open !== -1; open = css.indexOf("{", at)) {
    // Lo que precede a la llave, sin las sentencias sueltas que acaban en `;`.
    const prelude = (css.slice(at, open).split(";").at(-1) ?? "").trim();
    const close = closing(css, open);
    const body = css.slice(open + 1, close);
    if (prelude.startsWith("@")) {
      const inner = parseSheet(body);
      assert.equal(
        inner.conditional.size,
        0,
        `Condición anidada en ${prelude}`,
      );
      const condition = prelude.replace(/\s+/g, " ");
      const rules = sheet.conditional.get(condition) ?? new Map();
      for (const [selector, declarations] of inner.base)
        add(rules, selector, declarations);
      sheet.conditional.set(condition, rules);
    } else add(sheet.base, prelude, body);
    at = close + 1;
  }
  assert.equal(css.slice(at).trim(), "", "Texto suelto al final de la hoja");
  return sheet;
}

/**
 * Reglas que valen cuando se cumplen unas condiciones: las de siempre y, detrás, las de cada
 * condición, que por ir después ganan en la cascada.
 * @param {Sheet} sheet
 * @param {string[]} [conditions] Condiciones que se dan por cumplidas.
 * @returns {Rules}
 */
export function rulesFor(sheet, conditions = []) {
  const rules = new Map(sheet.base);
  for (const condition of conditions) {
    const extra = sheet.conditional.get(condition);
    assert.ok(extra, `La hoja no tiene la condición ${condition}`);
    for (const [selector, body] of extra)
      rules.set(selector, (rules.get(selector) ?? "") + body);
  }
  return rules;
}

/**
 * Reglas de una hoja sin condiciones.
 * @param {string} source
 * @returns {Rules}
 */
export const parseRules = (source) => rulesFor(parseSheet(source));

/**
 * Valor de una propiedad en un bloque de declaraciones: gana la última, como en la cascada.
 * @param {string} body
 * @param {string[]} properties Nombres equivalentes de la propiedad.
 * @returns {string | undefined}
 */
function declared(body, properties) {
  /** @type {string | undefined} */
  let value;
  for (const declaration of body.split(";")) {
    const colon = declaration.indexOf(":");
    if (colon === -1) continue;
    if (properties.includes(declaration.slice(0, colon).trim().toLowerCase()))
      value = declaration.slice(colon + 1).trim();
  }
  return value;
}

/**
 * @param {"color" | "background"} property
 * @returns {string[]}
 */
const namesOf = (property) => (property === "color" ? ["color"] : BACKGROUND);

/**
 * Si un selector pinta un color propio en esa propiedad (y no lo hereda ni lo deja sin pintar).
 * @param {Rules} rules
 * @param {string} selector
 * @param {"color" | "background"} property
 * @returns {boolean}
 */
export function paints(rules, selector, property) {
  const value = declared(rules.get(selector) ?? "", namesOf(property));
  return value !== undefined && !NOT_A_COLOR.includes(value.toLowerCase());
}

/**
 * @param {Rules} rules
 * @returns {boolean} Si alguna regla pinta un color o define una variable.
 */
export const bearsColor = (rules) =>
  [...rules].some(
    ([selector, body]) =>
      paints(rules, selector, "color") ||
      paints(rules, selector, "background") ||
      /(^|;)\s*--[\w-]+\s*:/.test(body),
  );

/** @param {string} literal */
function normalize(literal) {
  if (literal.toLowerCase() === "white") return "#ffffff";
  if (literal.length === 4)
    return "#" + [...literal.slice(1)].map((c) => c + c).join("");
  return literal;
}

/**
 * Sigue una cadena de `var(--x)` por las variables de `:root` hasta un color literal.
 * @param {Rules} rules
 * @param {string} value
 * @param {string[]} [seen]
 * @returns {string | undefined} El literal, o `undefined` si el valor no es un color medible.
 */
function resolve(rules, value, seen = []) {
  const name = REFERENCE.exec(value)?.[1];
  if (!name) return LITERAL.test(value) ? value : undefined;
  assert.ok(!seen.includes(name), `Variable circular ${name}`);
  const next = declared(rules.get(":root") ?? "", [name]);
  assert.ok(next, `Revisa la variable ${name} de :root`);
  return resolve(rules, next, [...seen, name]);
}

/**
 * Color de una propiedad de un selector, como `#rrggbb`. Admite colores hexadecimales,
 * `white` y `var(--x)` cuando la variable está definida en `:root`.
 * @param {Rules} rules Reglas de {@link rulesFor}.
 * @param {string} selector Selector exacto de la regla.
 * @param {"color" | "background"} property
 * @returns {string} Color en hexadecimal de seis dígitos.
 */
export function color(rules, selector, property) {
  const body = rules.get(selector);
  assert.ok(body, `Falta la regla ${selector}`);
  const value = declared(body, namesOf(property));
  const literal = value === undefined ? undefined : resolve(rules, value);
  assert.ok(literal, `Revisa el color ${selector} ${property}`);
  return normalize(literal);
}
