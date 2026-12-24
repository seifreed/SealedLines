// Lectura de una fuente Swift, la justa para la medida de capas: qué módulos importa, qué
// declara y qué nombres usa. No es un compilador: quita comentarios y literales de texto
// (conservando el código de sus interpolaciones) y recorre lo que queda palabra a palabra.

/** @import { SwiftFacts } from "./types.mjs" */

const WORD = /[\p{L}_][\p{L}\p{N}_]*/uy;
const TYPE_KEYWORDS = new Set(["struct", "class", "enum", "protocol", "actor"]);
const ALIAS_KEYWORDS = new Set(["typealias", "associatedtype"]);
const MEMBER_KEYWORDS = new Set(["func", "var", "let", "case"]);
// Tras `import` puede ir la clase de lo importado (`import struct Foundation.Data`).
const IMPORT_KINDS = new Set([
  ...TYPE_KEYWORDS,
  ...ALIAS_KEYWORDS,
  "func",
  "var",
  "let",
]);

/**
 * Lee un literal de texto que empieza en `start` y añade a `out` solo el código de sus
 * interpolaciones.
 * @param {string} text
 * @param {number} start Posición de la primera `#` o de la comilla.
 * @param {string[]} out
 * @returns {number} Posición siguiente al literal.
 */
function skipString(text, start, out) {
  let at = start;
  while (text[at] === "#") at += 1;
  const hashes = "#".repeat(at - start);
  const quote = text.startsWith('"""', at) ? '"""' : '"';
  const close = quote + hashes;
  const escape = `\\${hashes}`;
  at += quote.length;
  while (at < text.length && !text.startsWith(close, at)) {
    if (!text.startsWith(escape, at)) at += 1;
    else if (text[at + escape.length] === "(")
      at = skipInterpolation(text, at + escape.length + 1, out);
    else at += escape.length + 1;
  }
  return at + close.length;
}

/**
 * @param {string} text
 * @param {number} start Posición siguiente al paréntesis que abre la interpolación.
 * @param {string[]} out
 * @returns {number} Posición siguiente al paréntesis que la cierra.
 */
function skipInterpolation(text, start, out) {
  let depth = 1;
  let at = start;
  out.push(" ");
  while (at < text.length && depth > 0) {
    const next = skipTrivia(text, at, out);
    if (next !== at) {
      at = next;
      continue;
    }
    if (text[at] === "(") depth += 1;
    if (text[at] === ")") depth -= 1;
    if (depth > 0) out.push(text[at] ?? "");
    at += 1;
  }
  out.push(" ");
  return at;
}

/**
 * @param {string} text
 * @param {number} start Posición del `/*` que abre el comentario.
 * @returns {number} Posición siguiente al comentario. Los de bloque de Swift se anidan.
 */
function skipBlockComment(text, start) {
  let depth = 1;
  let at = start + 2;
  while (at < text.length && depth > 0) {
    const opens = text.startsWith("/*", at);
    const closes = text.startsWith("*/", at);
    if (opens) depth += 1;
    if (closes) depth -= 1;
    at += opens || closes ? 2 : 1;
  }
  return at;
}

/**
 * Salta un comentario o un literal de texto que empiece en `at`.
 * @param {string} text
 * @param {number} at
 * @param {string[]} out
 * @returns {number} La posición siguiente, o `at` si ahí no empieza ninguno.
 */
function skipTrivia(text, at, out) {
  if (text.startsWith("//", at)) {
    const end = text.indexOf("\n", at);
    return end < 0 ? text.length : end;
  }
  if (text.startsWith("/*", at)) {
    out.push(" ");
    return skipBlockComment(text, at);
  }
  if (text[at] === '"' || /^#+"/.test(text.slice(at, at + 8)))
    return skipString(text, at, out);
  return at;
}

/**
 * @param {string} text Fuente Swift.
 * @returns {string} El código, sin comentarios ni literales de texto.
 */
export function codeOf(text) {
  /** @type {string[]} */
  const out = [];
  let at = 0;
  while (at < text.length) {
    const next = skipTrivia(text, at, out);
    if (next === at) {
      out.push(text[at] ?? "");
      at += 1;
    } else at = next;
  }
  return out.join("");
}

/**
 * @param {string} code Código sin comentarios ni literales.
 * @returns {string[]} Palabras y signos sueltos, en orden.
 */
function tokens(code) {
  /** @type {string[]} */
  const found = [];
  let at = 0;
  while (at < code.length) {
    WORD.lastIndex = at;
    const word = WORD.exec(code);
    if (word) {
      found.push(word[0]);
      at = WORD.lastIndex;
    } else {
      const sign = code[at] ?? "";
      if (!/\s/.test(sign) && sign !== "`") found.push(sign);
      at += 1;
    }
  }
  return found;
}

const isWord = (/** @type {string | undefined} */ token) =>
  token !== undefined && /^[\p{L}_]/u.test(token);

/**
 * Una palabra del código con sus vecinas y lo que se lleva leído.
 * @typedef {object} Step
 * @property {string} token
 * @property {string} previous Vacío al principio.
 * @property {string} next Vacío al final.
 * @property {string} afterNext
 * @property {SwiftFacts} facts
 * @property {string[]} open Qué abrió cada llave abierta: un tipo, una extensión u otra cosa.
 * @property {{ pending: string }} scope Qué abrirá la próxima llave.
 */

/** Una declaración necesita un nombre detrás y no ser un miembro nombrado tras un punto. */
const declares = (/** @type {Step} */ { previous, next }) =>
  previous !== "." && isWord(next);

/**
 * Cada regla mira una palabra y dice si era suya. Se prueban en orden.
 * @type {((step: Step) => boolean)[]}
 */
const RULES = [
  ({ token, open, scope }) => {
    if (token !== "{" && token !== "}") return false;
    if (token === "{") open.push(scope.pending);
    else open.pop();
    scope.pending = "other";
    return true;
  },
  ({ token, next, afterNext, facts }) => {
    if (token !== "import" || !isWord(next)) return false;
    facts.imports.push(IMPORT_KINDS.has(next) ? afterNext : next);
    return true;
  },
  (step) => {
    // `class func` y `class var` son miembros, no una clase.
    if (!TYPE_KEYWORDS.has(step.token) || !declares(step)) return false;
    if (MEMBER_KEYWORDS.has(step.next)) return true;
    step.facts.types.push(step.next);
    step.scope.pending = "type";
    return true;
  },
  (step) => {
    if (!ALIAS_KEYWORDS.has(step.token) || !declares(step)) return false;
    step.facts.types.push(step.next);
    return true;
  },
  (step) => {
    if (step.token !== "extension" || !isWord(step.next)) return false;
    step.scope.pending = "extension";
    return true;
  },
  (step) => {
    if (!MEMBER_KEYWORDS.has(step.token) || !declares(step)) return false;
    const { facts, open, token, next } = step;
    if (open.length === 0 && token !== "case") facts.globals.push(next);
    else if (open.at(-1) === "extension") facts.extended.push(next);
    else facts.members.push(next);
    return true;
  },
  ({ token, previous, facts }) => {
    if (!isWord(token)) return false;
    (previous === "." ? facts.dotted : facts.names).push(token);
    return true;
  },
];

/**
 * @param {string} text Fuente Swift.
 * @returns {SwiftFacts} Lo que importa, declara y usa.
 */
export function factsOf(text) {
  const list = tokens(codeOf(text));
  /** @type {SwiftFacts} */
  const facts = {
    imports: [],
    types: [],
    globals: [],
    members: [],
    extended: [],
    names: [],
    dotted: [],
  };
  /** @type {string[]} */
  const open = [];
  const scope = { pending: "other" };
  list.forEach((token, index) => {
    const step = {
      token,
      previous: list[index - 1] ?? "",
      next: list[index + 1] ?? "",
      afterNext: list[index + 2] ?? "",
      facts,
      open,
      scope,
    };
    RULES.some((rule) => rule(step));
  });
  return facts;
}
