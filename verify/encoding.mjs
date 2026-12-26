import { base64url } from "jose";
import { check } from "./errors.mjs";

/** @import { ErrorCode } from "./errors.mjs" */

// Codificación portable: `Uint8Array`, WebCrypto y el base64url de `jose`. Sirve igual en Node
// y en un navegador; no usa `Buffer` ni `node:crypto`.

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
 * Bytes de un texto en base64url canónico; `null` si no lo es. Canónico es que al volver a
 * codificar los bytes salga el mismo texto: una sola regla que excluye los caracteres de fuera
 * del alfabeto, el relleno y los bits sobrantes del último carácter, que la biblioteca tolera.
 * También lo que no es un texto, que no es igual a la codificación de nada.
 * @param {unknown} text
 * @returns {Uint8Array | null}
 */
export function canonicalBytes(text) {
  try {
    const bytes = base64url.decode(String(text));
    return base64url.encode(bytes) === text ? bytes : null;
  } catch {
    return null;
  }
}

/**
 * Descodifica base64url canónico o rechaza con el código de la comprobación.
 * @param {unknown} text
 * @param {ErrorCode} code Código con el que se rechaza.
 * @returns {Uint8Array}
 */
export function decodeBase64Url(text, code) {
  const bytes = canonicalBytes(text);
  check(bytes !== null, code);
  return bytes;
}
