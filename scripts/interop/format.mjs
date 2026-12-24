// Constantes y nombres del formato que comparten quien emite y quien lee en el ensayo.
import { sha256 } from "../lib/hash.mjs";

/** Algoritmos de firma admitidos. */
export const ALGORITHMS = ["ES256"];
/** Tipo de cabecera de las entregas firmadas. */
export const DELIVERY_TYPE = "sealedlines-delivery+jwt";
/** Tipo de cabecera de los recibos SD-JWT. */
export const RECEIPT_TYPE = "sealedlines+sd-jwt";

/**
 * Nombre de la reclamación de una posición del recibo.
 * @param {number} slot Posición, desde 1.
 * @returns {string} `m001`, `m002`…
 */
export const slotName = (slot) => `m${String(slot).padStart(3, "0")}`;

/**
 * Identificador de un recibo: SHA-256 en base64url de su JWT emisor.
 * @param {string} presentation Recibo o presentación SD-JWT.
 * @returns {string} Identificador del recibo.
 */
export function receiptIdOf(presentation) {
  // `split` siempre devuelve al menos un elemento: sin `~`, el texto entero es el recibo.
  const [receipt = ""] = presentation.split("~");
  return sha256(Buffer.from(receipt, "ascii"), "base64url");
}
