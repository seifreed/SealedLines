import { base64url } from "jose";
import { VerifyError, check } from "./errors.mjs";

/** @import { ErrorCode } from "./errors.mjs" */

// Codificación portable: `Uint8Array`, WebCrypto y el base64url de `jose`. Sirve igual en Node
// y en un navegador; no usa `Buffer` ni `node:crypto`.

const BASE64URL = /^[A-Za-z0-9_-]+$/;
const encoder = new TextEncoder();

/**
 * Bytes UTF-8 de un texto.
 * @param {string} text
 * @returns {Uint8Array<ArrayBuffer>}
 */
export const utf8 = (text) => encoder.encode(text);

/**
 * Tamaño en bytes de un texto codificado en UTF-8.
 * @param {string} text
 * @returns {number}
 */
export const utf8Length = (text) => utf8(text).length;

/**
 * Resumen SHA-256 con WebCrypto.
 * @param {Uint8Array<ArrayBuffer>} bytes
 * @returns {Promise<Uint8Array<ArrayBuffer>>}
 */
export const sha256 = async (bytes) =>
  new Uint8Array(await crypto.subtle.digest("SHA-256", bytes));

/**
 * Resumen SHA-256 en base64url sin relleno.
 * @param {Uint8Array<ArrayBuffer>} bytes
 * @returns {Promise<string>}
 */
export const sha256Base64Url = async (bytes) =>
  base64url.encode(await sha256(bytes));

/**
 * Igualdad de dos secuencias de bytes públicas (no compara secretos).
 * @param {Uint8Array} left
 * @param {Uint8Array} right
 * @returns {boolean}
 */
export const sameBytes = (left, right) =>
  left.length === right.length && left.every((byte, i) => byte === right[i]);

/**
 * Descodifica base64url canónico: alfabeto estricto, sin relleno y sin bits sobrantes.
 * @param {unknown} text
 * @param {number} maxLength Longitud máxima del texto codificado.
 * @param {ErrorCode} code Código con el que se rechaza.
 * @returns {Uint8Array}
 */
export function decodeBase64Url(text, maxLength, code) {
  check(
    typeof text === "string" &&
      text.length > 0 &&
      BASE64URL.test(text) &&
      text.length <= maxLength,
    code,
  );
  let bytes;
  try {
    bytes = base64url.decode(text);
  } catch (error) {
    throw new VerifyError(code, { cause: error });
  }
  check(base64url.encode(bytes) === text, code);
  return bytes;
}
