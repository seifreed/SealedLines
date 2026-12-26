import { decodeBase64Url, utf8Length } from "./encoding.mjs";
import { check } from "./errors.mjs";
import {
  DIGEST_BYTES,
  MAX_PRESENTATION_BYTES,
  MAX_RECEIPT_BYTES,
  POSITION_DIGITS,
  RECEIPT_FIXED_CLAIMS,
} from "./limits.mjs";

/** @import { PositionName, Receipt } from "./types.mjs" */

const SEPARATOR = "~";

/**
 * Separa la presentación SD-JWT en el recibo firmado y sus revelaciones codificadas.
 * @param {string} presentation
 * @returns {{ receipt: string, disclosures: string[] }}
 */
export function splitPresentation(presentation) {
  check(utf8Length(presentation) <= MAX_PRESENTATION_BYTES, "E_SIZE");
  // Partir un texto da siempre al menos un trozo: el primero es el recibo.
  const [receipt, ...disclosures] = /** @type {[string, ...string[]]} */ (
    presentation.split(SEPARATOR)
  );
  check(utf8Length(receipt) <= MAX_RECEIPT_BYTES, "E_SIZE");
  // La presentación termina en separador: tras la última revelación no queda nada.
  check(disclosures.pop() === "", "E_SD_JWT");
  return { receipt, disclosures };
}

/**
 * Nombres de las declaraciones de posición de un recibo de `count` posiciones: `m001`, `m002`, …
 * @param {number} count
 * @returns {PositionName[]}
 */
export const positionNames = (count) =>
  Array.from(
    { length: count },
    /** @returns {PositionName} */
    (_, i) => `m${String(i + 1).padStart(POSITION_DIGITS, "0")}`,
  );

/**
 * Perfil del recibo: exactamente una declaración por posición, además de las fijas, y cada
 * una con un resumen canónico que no se repite.
 * @param {Receipt} claims
 * @param {PositionName[]} names Nombres de posición que debe tener el recibo.
 */
export function checkReceiptProfile(claims, names) {
  check(
    Object.keys(claims).length === names.length + RECEIPT_FIXED_CLAIMS,
    "E_PROFILE",
  );
  const digests = new Set();
  for (const name of names) {
    const slot = claims[name];
    check(slot !== undefined, "E_PROFILE");
    const [digest] = slot._sd;
    check(
      decodeBase64Url(digest, "E_PROFILE").length === DIGEST_BYTES &&
        !digests.has(digest),
      "E_PROFILE",
    );
    digests.add(digest);
  }
}
