// Lectura de una fuente Swift, la justa para la medida de capas: qué módulos importa, qué
// declara y qué nombres usa. No es un compilador: quita comentarios, literales de texto
// (conservando el código de sus interpolaciones) y literales de expresión regular, y recorre lo
// que queda palabra a palabra.

/** @import { SwiftFacts } from "./types.mjs" */

const WORD = /[\p{L}_][\p{L}\p{N}_]*/uy;
const TYPE_KEYWORDS = new Set(["struct", "class", "enum", "protocol", "actor"]);
const ALIAS_KEYWORDS = new Set(["typealias", "associatedtype"]);
const MEMBER_KEYWORDS = new Set(["func", "var", "let", "case"]);
// Tras una de estas y un nombre, o justo tras `init` o `subscript`, un `<` abre parámetros genéricos.
const GENERIC_KEYWORDS = new Set([...TYPE_KEYWORDS, "func", "typealias"]);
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

// Tras una de estas palabras empieza una expresión: una `/` detrás no divide nada.
const BEFORE_EXPRESSION = new Set([
  "return",
  "in",
  "case",
  "try",
  "await",
  "throw",
  "if",
  "guard",
  "while",
  "where",
  "else",
  "switch",
  "is",
  "as",
]);

/**
 * @param {string[]} out Código ya leído, carácter a carácter.
 * @returns {string} Lo último escrito que no es espacio: una palabra entera o un signo.
 */
function lastWritten(out) {
  let end = out.length - 1;
  while (end >= 0 && /^\s*$/.test(out[end] ?? "")) end -= 1;
  let start = end;
  while (start >= 0 && /^[\p{L}\p{N}_]$/u.test(out[start] ?? "")) start -= 1;
  return start === end
    ? (out[end] ?? "")
    : out.slice(start + 1, end + 1).join("");
}

/**
 * Dónde acaba el literal de expresión regular que empieza en `at`, si empieza uno. Lleva
 * almohadillas (`#/…/#`, que puede ocupar varias líneas) o va entre barras en una sola línea.
 * Una barra sola también divide: es un literal si delante no hay un operando (un nombre, un
 * número o un cierre), si detrás no hay un espacio y si la línea trae la barra que lo cierra.
 * Dentro no hay código Swift, así que se salta entero: una comilla suya no abre ningún texto.
 * @param {string} text
 * @param {number} at
 * @param {string[]} out
 * @returns {number} La posición siguiente al literal, o `at` si ahí no empieza ninguno.
 */
function skipRegex(text, at, out) {
  let open = at;
  while (text[open] === "#") open += 1;
  const hashes = open - at;
  if (text[open] !== "/" || (hashes === 0 && divides(text, open, out)))
    return at;
  const end = regexEnd(text, open + 1, `/${"#".repeat(hashes)}`, hashes === 0);
  if (end > at) out.push(" ");
  return end > at ? end : at;
}

/**
 * @param {string} text
 * @param {number} slash Posición de una barra sin almohadillas delante.
 * @param {string[]} out
 * @returns {boolean} La barra divide (o no abre nada): delante hay un operando o detrás un espacio.
 */
function divides(text, slash, out) {
  const before = lastWritten(out);
  const operand =
    /^[\p{L}\p{N}_)\]}]/u.test(before) && !BEFORE_EXPRESSION.has(before);
  return operand || /^[\s/*]?$/.test(text[slash + 1] ?? "");
}

/**
 * @param {string} text
 * @param {number} from Posición siguiente a la barra que abre el literal.
 * @param {string} close Lo que lo cierra: la barra y sus almohadillas.
 * @param {boolean} oneLine El literal no puede pasar de la línea.
 * @returns {number} La posición siguiente al cierre, o -1 si no se cierra.
 */
function regexEnd(text, from, close, oneLine) {
  for (let end = from; end < text.length; end += 1) {
    if (text[end] === "\\") end += 1;
    else if (oneLine && text[end] === "\n") return -1;
    else if (text.startsWith(close, end)) return end + close.length;
  }
  return -1;
}

/**
 * Salta un comentario, un literal de texto o uno de expresión regular que empiece en `at`.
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
  if (text[at] === "/" || text[at] === "#") return skipRegex(text, at, out);
  return at;
}

/**
 * @param {string} text Fuente Swift.
 * @returns {string} El código, sin comentarios ni literales de texto o de expresión regular.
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
 * @property {string} qualifier La palabra de antes del punto, si `previous` es un punto.
 * @property {string} next Vacío al final.
 * @property {string} afterNext
 * @property {SwiftFacts} facts
 * @property {string[]} open Qué abrió cada llave abierta: un tipo, una extensión u otra cosa.
 * @property {{ pending: string, generic: number }} scope Qué abrirá la próxima llave, y cuántos
 *   `<` de una lista de parámetros genéricos siguen abiertos.
 * @property {string} module Nombre del módulo de la fuente; vacío si no se conoce.
 */

/**
 * Una declaración necesita un nombre detrás, no ser un miembro nombrado tras un punto y no ser
 * la clase de lo importado (`import struct Foundation.Data` no declara nada).
 */
const declares = (/** @type {Step} */ { previous, next }) =>
  previous !== "." && previous !== "import" && isWord(next);

/** Un `<` tras el nombre de una declaración, o tras `init` o `subscript`, abre sus genéricos. */
const opensGenerics = (/** @type {Step} */ { previous, qualifier }) =>
  previous === "init" ||
  previous === "subscript" ||
  (isWord(previous) && GENERIC_KEYWORDS.has(qualifier));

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
  // Los parámetros genéricos de una declaración (`func f<T: P, U>`): nombres propios de la
  // fuente, no del sistema.
  (step) => {
    const { token, previous, scope, facts } = step;
    if (token === "<" && (scope.generic > 0 || opensGenerics(step)))
      scope.generic += 1;
    else if (token === ">" && scope.generic > 0) scope.generic -= 1;
    else if (scope.generic === 1 && isWord(token) && "<,".includes(previous))
      facts.generics.push(token);
    return false;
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
    if (token !== "case") facts.bound.push(next);
    if (open.length === 0 && token !== "case") facts.globals.push(next);
    else if (open.at(-1) === "extension") facts.extended.push(next);
    // Lo declarado dentro de una función o de un cierre es local: no es miembro de nada.
    else if (open.at(-1) === "type") facts.members.push(next);
    return true;
  },
  ({ token, previous, qualifier, next, module, facts }) => {
    if (!isWord(token)) return false;
    // `Módulo.Nombre` nombra lo mismo que `Nombre`: el punto no lo hace miembro de nada.
    const member = previous === "." && (module === "" || qualifier !== module);
    (member ? facts.dotted : facts.names).push(token);
    if (!member && next === "(") facts.called.push(token);
    // Un parámetro (`nombre:`) o el de un cierre o un bucle (`nombre in`).
    if (!member && (next === ":" || next === "in")) facts.bound.push(token);
    return true;
  },
];

/**
 * @param {string} text Fuente Swift.
 * @param {string} [module] Nombre del módulo al que pertenece la fuente.
 * @returns {SwiftFacts} Lo que importa, declara y usa.
 */
export function factsOf(text, module = "") {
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
    generics: [],
    called: [],
    bound: [],
  };
  /** @type {string[]} */
  const open = [];
  const scope = { pending: "other", generic: 0 };
  list.forEach((token, index) => {
    const step = {
      token,
      previous: list[index - 1] ?? "",
      qualifier: list[index - 2] ?? "",
      next: list[index + 1] ?? "",
      afterNext: list[index + 2] ?? "",
      facts,
      open,
      scope,
      module,
    };
    RULES.some((rule) => rule(step));
  });
  return facts;
}
