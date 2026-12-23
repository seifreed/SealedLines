import { createHash } from "node:crypto";
import { check } from "./errors.mjs";

/** @import { ErrorCode } from "./errors.mjs" */

const BASE64URL = /^[A-Za-z0-9_-]+$/;

/**
 * Resumen SHA-256 en base64url sin relleno.
 * @param {Uint8Array} bytes
 * @returns {string}
 */
export const sha256Base64Url = (bytes) =>
  createHash("sha256").update(bytes).digest("base64url");

/**
 * Descodifica base64url canónico: alfabeto estricto, sin relleno y sin bits sobrantes.
 * @param {unknown} text
 * @param {number} maxLength Longitud máxima del texto codificado.
 * @param {ErrorCode} code Código con el que se rechaza.
 * @returns {Buffer}
 */
export function decodeBase64Url(text, maxLength, code) {
  check(
    typeof text === "string" &&
      text.length > 0 &&
      BASE64URL.test(text) &&
      text.length <= maxLength,
    code,
  );
  const bytes = Buffer.from(text, "base64url");
  check(bytes.toString("base64url") === text, code);
  return bytes;
}
