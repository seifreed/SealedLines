// Lectura con la segunda implementación: firma exterior de la entrega y recibo SD-JWT.
import assert from "node:assert/strict";
import { compactVerify } from "jose";
import { isSignedDelivery } from "./documents.mjs";
import { ALGORITHMS } from "./format.mjs";
import { sdJwt } from "./sdjwt.mjs";

/**
 * @import { SignedDelivery } from "./documents.mjs"
 * @import { SdJwt } from "./sdjwt.mjs"
 */

/**
 * Clave pública del emisor tal como la importa `jose`.
 * @typedef {CryptoKey | Uint8Array} PublicKey
 */

/**
 * Lector SD-JWT de la biblioteca TS que verifica la firma del emisor.
 * @param {PublicKey} key Clave pública del emisor.
 * @param {string} [type] Tipo de cabecera exigido; sin él solo se comprueba la firma.
 * @returns {SdJwt} Instancia que solo verifica.
 */
export const createReader = (key, type) =>
  sdJwt({
    verifier: async (data, signature) => {
      try {
        const { protectedHeader } = await compactVerify(
          `${data}.${signature}`,
          key,
          { algorithms: ALGORITHMS },
        );
        return type === undefined || protectedHeader.typ === type;
      } catch {
        return false;
      }
    },
  });

/**
 * Verifica la firma exterior de un sobre y devuelve la entrega firmada.
 * @param {{ delivery: string }} envelope Sobre con la entrega compacta.
 * @param {PublicKey} key Clave pública del emisor.
 * @returns {Promise<{ type: string | undefined, payload: SignedDelivery }>} Tipo de cabecera
 *   y carga útil de la entrega.
 */
export async function openDelivery(envelope, key) {
  const result = await compactVerify(envelope.delivery, key, {
    algorithms: ALGORITHMS,
  });
  /** @type {unknown} */
  const payload = JSON.parse(Buffer.from(result.payload).toString("utf8"));
  assert.ok(isSignedDelivery(payload), "La entrega firmada no tiene su forma");
  return { type: result.protectedHeader.typ, payload };
}
