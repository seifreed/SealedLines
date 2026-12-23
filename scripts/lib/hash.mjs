import { createHash } from "node:crypto";

/**
 * Resumen de unos datos con el algoritmo indicado.
 * @param {string} algorithm Nombre del algoritmo para `node:crypto` (p. ej. `sha256`).
 * @param {string | Uint8Array} data Datos de entrada.
 * @param {import("node:crypto").BinaryToTextEncoding} [encoding] Codificación del resultado.
 * @returns {string} Resumen codificado.
 */
export const digest = (algorithm, data, encoding = "hex") =>
  createHash(algorithm).update(data).digest(encoding);

/**
 * SHA-256 de unos datos.
 * @param {string | Uint8Array} data Datos de entrada.
 * @param {import("node:crypto").BinaryToTextEncoding} [encoding] Codificación del resultado.
 * @returns {string} Resumen codificado, hexadecimal si no se indica otra cosa.
 */
export const sha256 = (data, encoding = "hex") =>
  digest("sha256", data, encoding);
