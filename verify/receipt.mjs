import { decodeBase64Url } from "./encoding.mjs";
import { check } from "./errors.mjs";
import {
  DIGEST_BASE64URL,
  DIGEST_BYTES,
  MAX_PRESENTATION_BYTES,
  MAX_RECEIPT_BYTES,
  POSITION_DIGITS,
  RECEIPT_FIXED_CLAIMS,
} from "./limits.mjs";

/** @import { Receipt, ReceiptSlot } from "./types.mjs" */

const SEPARATOR = "~";

/**
 * Separa la presentación SD-JWT en el recibo firmado y sus revelaciones codificadas.
 * @param {string} presentation
 * @returns {{ receipt: string, disclosures: string[] }}
 */
export function splitPresentation(presentation) {
  check(Buffer.byteLength(presentation) <= MAX_PRESENTATION_BYTES, "E_SIZE");
  const [receipt, ...disclosures] = presentation.split(SEPARATOR);
  check(Buffer.byteLength(receipt) <= MAX_RECEIPT_BYTES, "E_SIZE");
  // La presentación termina en separador: tras la última revelación no queda nada.
  check(disclosures.pop() === "", "E_SD_JWT");
  return { receipt, disclosures };
}

/**
 * Nombres de las declaraciones de posición de un recibo de `count` posiciones: `m001`, `m002`, …
 * @param {number} count
 * @returns {string[]}
 */
export const positionNames = (count) =>
  Array.from(
    { length: count },
    (_, i) => `m${String(i + 1).padStart(POSITION_DIGITS, "0")}`,
  );

/**
 * Perfil del recibo: exactamente una declaración por posición, además de las fijas, y cada
 * una con un resumen canónico que no se repite.
 * @param {Receipt} claims
 * @param {string[]} names Nombres de posición que debe tener el recibo.
 */
export function checkReceiptProfile(claims, names) {
  check(
    Object.keys(claims).length === claims.n + RECEIPT_FIXED_CLAIMS &&
      names.every((name) => Object.hasOwn(claims, name)),
    "E_PROFILE",
  );
  const digests = new Set();
  for (const name of names) {
    const [digest] = /** @type {ReceiptSlot} */ (claims[name])._sd;
    check(
      decodeBase64Url(digest, DIGEST_BASE64URL, "E_PROFILE").length ===
        DIGEST_BYTES && !digests.has(digest),
      "E_PROFILE",
    );
    digests.add(digest);
  }
}

/**
 * Las posiciones que declara la entrega están dentro del recibo y en orden creciente.
 * @param {number[]} slots
 * @param {number} count Número de posiciones del recibo.
 */
export function checkDeclaredSlots(slots, count) {
  check(
    slots.every((slot, i) => slot <= count && (i === 0 || slot > slots[i - 1])),
    "E_POSITION",
  );
}
