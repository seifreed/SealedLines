import { parseTree } from "jsonc-parser";
import { VerifyError, check } from "./errors.mjs";
import { isRecord } from "./guards.mjs";
import {
  MAX_FILE,
  MAX_JSON_DEPTH,
  MAX_REQUEST_BYTES,
  UTF8_BOM,
} from "./limits.mjs";

/**
 * @import { Node } from "jsonc-parser"
 * @import { SchemaName, Validators } from "./contracts.mjs"
 * @import { Documents, FormatVersion } from "./types.mjs"
 */

/**
 * Clase de documento, que elige su contrato.
 * @typedef {keyof Documents} DocumentName
 */

const UNSIGNED_INTEGER = /^(0|[1-9][0-9]*)$/;

/**
 * Texto de un documento: UTF-8 válido y sin marca de orden de bytes.
 * @param {Uint8Array} bytes
 * @returns {string}
 */
function decodeUtf8(bytes) {
  check(!UTF8_BOM.every((byte, i) => bytes[i] === byte), "E_ENCODING");
  try {
    return new TextDecoder("utf-8", { fatal: true }).decode(bytes);
  } catch (error) {
    throw new VerifyError("E_ENCODING", { cause: error });
  }
}

const QUOTE = 0x22;
const BACKSLASH = 0x5c;
const SLASH = 0x2f;
const FIRST_PRINTABLE = 0x20;
const OPENERS = new Set([0x5b, 0x7b]);
const CLOSERS = new Set([0x5d, 0x7d]);

/**
 * Posición siguiente al texto entre comillas que empieza en `start`. Un carácter de control,
 * también tras una barra inversa, o el final sin cerrar lo descartan: así el texto acaba donde
 * acabaría para cualquier analizador, también uno tolerante.
 * @param {string} text
 * @param {number} start Posición de la comilla que lo abre.
 * @returns {number}
 */
function skipString(text, start) {
  for (let at = start + 1; at < text.length; at++) {
    const unit = text.charCodeAt(at);
    check(unit >= FIRST_PRINTABLE, "E_JSON");
    if (unit === QUOTE) return at + 1;
    if (unit === BACKSLASH)
      check(text.charCodeAt(++at) >= FIRST_PRINTABLE, "E_JSON");
  }
  throw new VerifyError("E_JSON");
}

/**
 * Acota el anidamiento sin recursión y antes de construir ningún árbol: un documento con miles
 * de niveles se rechaza aquí en lugar de desbordar la pila del analizador. Cuenta listas y
 * objetos abiertos fuera de los textos, como el núcleo Rust. Fuera de un texto no admite barras,
 * para que nada que un analizador tolerante tome por comentario esconda niveles.
 * @param {string} text
 */
function checkDepth(text) {
  let depth = 0;
  let at = 0;
  while (at < text.length) {
    const unit = text.charCodeAt(at);
    if (unit === QUOTE) {
      at = skipString(text, at);
      continue;
    }
    check(unit !== SLASH, "E_JSON");
    if (OPENERS.has(unit)) check(++depth <= MAX_JSON_DEPTH, "E_JSON");
    else if (CLOSERS.has(unit)) depth--;
    at++;
  }
}

/**
 * Claves bien formadas y sin repetir; después, sus valores.
 * @param {Node} node
 * @param {string} text
 */
function checkObject(node, text) {
  const names = new Set();
  for (const property of node.children ?? []) {
    const [key, value] = property.children ?? [];
    check(key && value, "E_JSON");
    check(key.value.isWellFormed() && !names.has(key.value), "E_JSON");
    names.add(key.value);
    checkNode(value, text);
  }
}

/**
 * Solo enteros sin signo, escritos sin ceros a la izquierda y representables sin pérdida.
 * @param {Node} node
 * @param {string} text
 */
function checkNumber(node, text) {
  const literal = text.slice(node.offset, node.offset + node.length);
  check(
    UNSIGNED_INTEGER.test(literal) && Number.isSafeInteger(node.value),
    "E_JSON",
  );
}

/**
 * Recorre el árbol sintáctico y rechaza lo que `JSON.parse` aceptaría en silencio. La
 * recursión es segura: `checkDepth` ya ha acotado los niveles.
 * @param {Node} node
 * @param {string} text Texto original, para leer los números tal como están escritos.
 */
function checkNode(node, text) {
  switch (node.type) {
    case "object":
      return checkObject(node, text);
    case "array":
      for (const child of node.children ?? []) checkNode(child, text);
      return;
    case "number":
      return checkNumber(node, text);
    case "string":
      return check(node.value.isWellFormed(), "E_JSON");
  }
}

/**
 * JSON estricto: sin comentarios, comas finales, claves repetidas, números no enteros,
 * Unicode mal formado ni anidamiento excesivo.
 * @param {string} text
 * @returns {unknown} Valor analizado, aún sin validar contra un contrato.
 */
function parseStrictJson(text) {
  /** @type {import("jsonc-parser").ParseError[]} */
  const errors = [];
  checkDepth(text);
  const tree = parseTree(text, errors, {
    disallowComments: true,
    allowTrailingComma: false,
    allowEmptyContent: false,
  });
  check(tree && errors.length === 0, "E_JSON");
  checkNode(tree, text);
  try {
    return JSON.parse(text);
  } catch (error) {
    throw new VerifyError("E_JSON", { cause: error });
  }
}

/**
 * Valor de un documento aún sin contrato: tamaño, codificación y JSON estricto, en ese orden.
 * @param {Uint8Array} bytes
 * @param {number} [limit] Tamaño máximo en bytes; por defecto, el de un archivo.
 * @returns {unknown}
 * @throws {VerifyError} `E_SIZE`, `E_ENCODING` o `E_JSON`.
 */
export function parseDocument(bytes, limit = MAX_FILE) {
  check(bytes.length > 0 && bytes.length <= limit, "E_SIZE");
  return parseStrictJson(decodeUtf8(bytes));
}

/**
 * Contrato que corresponde a un documento. El sobre declara su propia versión; a la entrega y
 * al recibo se la fija el sobre que los transporta. Cabecera y revelación son comunes.
 * @param {DocumentName} name
 * @param {unknown} value
 * @param {FormatVersion} version
 * @returns {SchemaName}
 */
function schemaFor(name, value, version) {
  if (name === "envelope")
    return isRecord(value) && value.v === 2 ? "envelope-v2" : "envelope";
  if (version === 2 && (name === "delivery" || name === "receipt"))
    return `${name}-v2`;
  return name;
}

/**
 * Valida un valor contra el contrato de su clase de documento. Es lo único que da tipo a un
 * valor leído: a partir de aquí el código confía en la forma que el contrato garantiza.
 * @template {DocumentName} N
 * @param {Validators} validators
 * @param {N} name
 * @param {unknown} value
 * @param {FormatVersion} version
 * @returns {value is Documents[N]}
 */
const fulfils = (validators, name, value, version) =>
  validators[schemaFor(name, value, version)](value);

/**
 * Cómo se lee un documento.
 * @typedef {object} ReadOptions
 * @property {number} [limit] Tamaño máximo en bytes; por defecto, el de un archivo.
 * @property {FormatVersion} [version] Versión del sobre que transporta el documento; por defecto, 1.
 */

/**
 * Lee un documento: tamaño, codificación, JSON estricto y contrato, en ese orden. El tope propio
 * de una petición, menor que el de un archivo, se comprueba al final: hasta que el contrato no
 * dice que el sobre es una petición no se sabe que le corresponde.
 *
 * `version` elige el contrato del contenido firmado (entrega y recibo) y la fija el sobre que lo
 * transporta. El sobre declara la suya: con `v` = 2 se valida contra el contrato v2, que solo
 * admite `initial` y `grant`; la petición no tiene versión 2.
 * @template {DocumentName} N
 * @param {Validators} validators Contratos compilados, que aporta el adaptador del entorno.
 * @param {N} name
 * @param {Uint8Array} bytes
 * @param {ReadOptions} [options]
 * @returns {Documents[N]} Valor que cumple el contrato de `name`.
 * @throws {VerifyError} `E_SIZE`, `E_ENCODING`, `E_JSON` o `E_SCHEMA`.
 */
export function readDocument(validators, name, bytes, options = {}) {
  const { limit = MAX_FILE, version = 1 } = options;
  const value = parseDocument(bytes, limit);
  const isRequest =
    name === "envelope" && isRecord(value) && value.kind === "request";
  check(fulfils(validators, name, value, version), "E_SCHEMA");
  if (isRequest) check(bytes.length <= MAX_REQUEST_BYTES, "E_SIZE");
  return value;
}
