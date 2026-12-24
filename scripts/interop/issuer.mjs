// Emisión con la segunda implementación: claves efímeras, recibo y sobres de intercambio.
import {
  generateKeyPairSync,
  randomBytes,
  randomUUID,
  sign,
} from "node:crypto";
import { writeFile } from "node:fs/promises";
import { join } from "node:path";
import { CompactSign } from "jose";
import {
  DELIVERY_TYPE,
  RECEIPT_TYPE,
  receiptIdOf,
  slotName,
} from "./format.mjs";
import { sdJwt } from "./sdjwt.mjs";

/** @import { SdJwt } from "./sdjwt.mjs" */

/**
 * Emisor de la segunda implementación.
 * @typedef {object} Signer
 * @property {import("node:crypto").KeyObject} privateKey Clave privada efímera.
 * @property {object} jwk Clave pública como JWK mínimo.
 * @property {SdJwt} issuer Instancia SD-JWT que emite y presenta.
 */

/**
 * Recibo emitido, listo para repartirse en sobres.
 * @typedef {object} Emission
 * @property {number} version Versión de formato de las entregas.
 * @property {string} receipt Recibo SD-JWT completo.
 * @property {string} receiptId Identificador del recibo.
 * @property {string} requestId Identificador de la petición de contexto.
 */

/**
 * Emisor efímero de la segunda implementación: par de claves P-256 nuevo en cada ensayo.
 * @returns {Signer} Clave privada, clave pública como JWK mínimo e instancia SD-JWT que emite
 *   y presenta.
 */
export function createSigner() {
  const { privateKey, publicKey } = generateKeyPairSync("ec", {
    namedCurve: "P-256",
  });
  const { kty, crv, x, y } = publicKey.export({ format: "jwk" });
  const issuer = sdJwt({
    signAlg: "ES256",
    saltGenerator: async () => randomBytes(32).toString("base64url"),
    signer: async (data) =>
      sign("sha256", Buffer.from(data), {
        key: privateKey,
        dsaEncoding: "ieee-p1363",
      }).toString("base64url"),
  });
  return { privateKey, jwk: { kty, crv, x, y }, issuer };
}

/**
 * Emite con la segunda implementación un recibo de mensajes ficticios.
 * @param {Signer} signer Emisor de la segunda implementación.
 * @param {object} shape Forma del recibo.
 * @param {number} shape.version Versión de formato.
 * @param {number} shape.positions Número de posiciones del recibo.
 * @param {(slot: number) => string | null} shape.textOf Texto del mensaje de una posición, o
 *   `null` si la posición es relleno y se cubre con un resumen señuelo de la biblioteca.
 * @returns {Promise<Emission>} Emisión lista para repartir con {@link writeEnvelopes}.
 */
export async function issueReceipt(signer, { version, positions, textOf }) {
  /** @type {Record<string, unknown>} */
  const claims = { v: version, iss: `urn:uuid:${randomUUID()}`, n: positions };
  /** @type {Record<string, object>} */
  const frame = {};
  for (let slot = 1; slot <= positions; slot++) {
    const name = slotName(slot);
    const text = textOf(slot);
    claims[name] = text ? { [name]: { alias: "A", text } } : {};
    frame[name] = text ? { _sd: [name] } : { _sd_decoy: 1 };
  }
  const receipt = await signer.issuer.issue(claims, frame, {
    header: { typ: RECEIPT_TYPE },
  });
  return {
    version,
    receipt,
    receiptId: receiptIdOf(receipt),
    requestId: randomUUID(),
  };
}

/**
 * @param {Signer} signer
 * @param {Emission} emission
 * @param {"initial" | "grant"} kind
 * @param {number} slot
 * @returns {Promise<string>}
 */
async function makeDelivery(signer, emission, kind, slot) {
  const name = slotName(slot);
  const presentation = await signer.issuer.present(emission.receipt, {
    [name]: { [name]: true },
  });
  const payload = {
    v: emission.version,
    kind,
    receiptId: emission.receiptId,
    slots: [slot],
    presentation,
    ...(kind === "grant" ? { requestId: emission.requestId } : {}),
  };
  return new CompactSign(Buffer.from(JSON.stringify(payload)))
    .setProtectedHeader({ alg: "ES256", typ: DELIVERY_TYPE })
    .sign(signer.privateKey);
}

/**
 * Escribe los tres sobres de una emisión: entrega inicial, petición de contexto y ampliación.
 * @param {string} directory Carpeta de destino.
 * @param {Signer} signer Emisor de la segunda implementación.
 * @param {Emission & { initialSlot: number, grantSlot: number }} emission Emisión que se
 *   reparte, con la posición revelada en la entrega inicial y la pedida en la ampliación.
 */
export async function writeEnvelopes(directory, signer, emission) {
  const { version, receiptId, requestId, initialSlot, grantSlot } = emission;
  /**
   * @param {string} name
   * @param {object} envelope
   */
  const write = (name, envelope) =>
    writeFile(join(directory, name), JSON.stringify(envelope));
  await write("initial.slines", {
    v: version,
    kind: "initial",
    key: signer.jwk,
    delivery: await makeDelivery(signer, emission, "initial", initialSlot),
  });
  await write("request.slines", {
    v: 1,
    kind: "request",
    receiptId,
    requestId,
    slot: grantSlot,
  });
  await write("grant.slines", {
    v: version,
    kind: "grant",
    delivery: await makeDelivery(signer, emission, "grant", grantSlot),
  });
}
