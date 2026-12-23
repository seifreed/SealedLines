import { parseTree } from "jsonc-parser";
import { VerifyError, check } from "./errors.mjs";
import {
  MAX_FILE,
  MAX_JSON_DEPTH,
  MAX_REQUEST_BYTES,
  UTF8_BOM,
} from "./limits.mjs";
import { loadValidators } from "./schemas.mjs";

/**
 * @import { Node } from "jsonc-parser"
 * @import { SchemaName } from "./schemas.mjs"
 * @import { FormatVersion } from "./types.mjs"
 */

/**
 * Clase de documento, que elige su contrato.
 * @typedef {"envelope" | "header" | "delivery" | "receipt" | "disclosure"} DocumentName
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

/**
 * Claves bien formadas y sin repetir; después, sus valores.
 * @param {Node} node
 * @param {string} text
 * @param {number} depth
 */
function checkObject(node, text, depth) {
  const names = new Set();
  for (const property of node.children ?? []) {
    const [key, value] = property.children ?? [];
    check(key.value.isWellFormed() && !names.has(key.value), "E_JSON");
    names.add(key.value);
    checkNode(value, text, depth + 1);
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
 * Recorre el árbol sintáctico y rechaza lo que `JSON.parse` aceptaría en silencio.
 * @param {Node} node
 * @param {string} text Texto original, para leer los números tal como están escritos.
 * @param {number} depth Nivel del nodo; la raíz es 1.
 */
function checkNode(node, text, depth) {
  check(depth <= MAX_JSON_DEPTH, "E_JSON");
  switch (node.type) {
    case "object":
      return checkObject(node, text, depth);
    case "array":
      for (const child of node.children ?? [])
        checkNode(child, text, depth + 1);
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
 * @returns {any} Valor analizado, aún sin validar contra un contrato.
 */
function parseStrictJson(text) {
  /** @type {import("jsonc-parser").ParseError[]} */
  const errors = [];
  const tree = parseTree(text, errors, {
    disallowComments: true,
    allowTrailingComma: false,
    allowEmptyContent: false,
  });
  check(tree && errors.length === 0, "E_JSON");
  checkNode(tree, text, 1);
  try {
    return JSON.parse(text);
  } catch (error) {
    throw new VerifyError("E_JSON", { cause: error });
  }
}

/**
 * Contrato que corresponde a un documento. El sobre declara su propia versión; a la entrega y
 * al recibo se la fija el sobre que los transporta. Cabecera y revelación son comunes.
 * @param {DocumentName} name
 * @param {any} value
 * @param {FormatVersion} version
 * @returns {SchemaName}
 */
function schemaFor(name, value, version) {
  if (name === "envelope") return value?.v === 2 ? "envelope-v2" : "envelope";
  if (version === 2 && (name === "delivery" || name === "receipt"))
    return `${name}-v2`;
  return name;
}

/**
 * Lee un documento: tamaño, codificación, JSON estricto y contrato, en ese orden.
 *
 * `version` elige el contrato del contenido firmado (entrega y recibo) y la fija el sobre que lo
 * transporta. El sobre declara la suya: con `v` = 2 se valida contra el contrato v2, que solo
 * admite `initial` y `grant`; la petición no tiene versión 2.
 * @param {DocumentName} name
 * @param {Uint8Array} bytes
 * @param {number} [limit] Tamaño máximo en bytes.
 * @param {FormatVersion} [version] Versión del sobre que transporta el documento.
 * @returns {any} Valor que cumple el contrato de `name`.
 * @throws {VerifyError} `E_SIZE`, `E_ENCODING`, `E_JSON`, `E_SCHEMA` o `E_SCHEMAS_UNAVAILABLE`.
 */
export function document(name, bytes, limit = MAX_FILE, version = 1) {
  const validators = loadValidators();
  check(bytes.length > 0 && bytes.length <= limit, "E_SIZE");
  const value = parseStrictJson(decodeUtf8(bytes));
  check(validators[schemaFor(name, value, version)](value), "E_SCHEMA");
  if (name === "envelope" && value.kind === "request")
    check(bytes.length <= MAX_REQUEST_BYTES, "E_SIZE");
  return value;
}
