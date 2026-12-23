import assert from "node:assert/strict";
import {
  createHash,
  generateKeyPairSync,
  randomBytes,
  randomUUID,
  sign,
} from "node:crypto";
import { writeFile } from "node:fs/promises";
import { join } from "node:path";
import { CompactSign, compactVerify } from "jose";
import { SdJwtInstance } from "@sd-jwt/core";
import { sha256 } from "../lib/hash.mjs";
import { outcome, run } from "../lib/process.mjs";

const ALGORITHMS = ["ES256"];
/** Tipo de cabecera de las entregas firmadas. */
export const DELIVERY_TYPE = "sealedlines-delivery+jwt";
/** Tipo de cabecera de los recibos SD-JWT. */
export const RECEIPT_TYPE = "sealedlines+sd-jwt";

/**
 * Ejecuta cargo capturando su salida para no ensuciar un ensayo correcto; si falla, la
 * muestra entera junto al motivo, que de otro modo se perdería tras la aserción.
 * @param {string[]} args Argumentos de cargo.
 * @param {string} expectation Mensaje de la aserción si cargo no termina bien.
 * @param {NodeJS.ProcessEnv} [env] Entorno del proceso; por omisión, el heredado.
 */
export function cargo(args, expectation, env) {
  const result = run("cargo", args, env ? { env } : {});
  if (result.status !== 0) {
    process.stderr.write(result.stdout ?? "");
    process.stderr.write(result.stderr ?? "");
    console.error(`Falló cargo ${args[0]} (${outcome(result)}).`);
  }
  assert.equal(result.status, 0, expectation);
}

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
export const receiptIdOf = (presentation) =>
  sha256(Buffer.from(presentation.split("~")[0], "ascii"), "base64url");

const sdJwt = (roles) =>
  new SdJwtInstance({
    hashAlg: "sha-256",
    hasher: async (data, algorithm) =>
      new Uint8Array(
        createHash(algorithm.replace("-", "")).update(data).digest(),
      ),
    ...roles,
  });

/**
 * Lector SD-JWT de la biblioteca TS que verifica la firma del emisor.
 * @param {CryptoKey} key Clave pública del emisor.
 * @param {string} [type] Tipo de cabecera exigido; sin él solo se comprueba la firma.
 * @returns {SdJwtInstance} Instancia que solo verifica.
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
 * Emisor efímero de la segunda implementación: par de claves P-256 nuevo en cada ensayo.
 * @returns {{ privateKey: import("node:crypto").KeyObject, jwk: object, issuer: SdJwtInstance }}
 *   Clave privada, clave pública como JWK mínimo e instancia SD-JWT que emite y presenta.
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
 * Verifica la firma exterior de un sobre y devuelve la entrega firmada.
 * @param {{ delivery: string }} envelope Sobre con la entrega compacta.
 * @param {CryptoKey} key Clave pública del emisor.
 * @returns {Promise<{ type: string | undefined, payload: object }>} Tipo de cabecera y carga
 *   útil de la entrega.
 */
export async function openDelivery(envelope, key) {
  const result = await compactVerify(envelope.delivery, key, {
    algorithms: ALGORITHMS,
  });
  return {
    type: result.protectedHeader.typ,
    payload: JSON.parse(Buffer.from(result.payload).toString("utf8")),
  };
}

/**
 * Emite con la segunda implementación un recibo de mensajes ficticios.
 * @param {ReturnType<typeof createSigner>} signer Emisor de la segunda implementación.
 * @param {object} shape Forma del recibo.
 * @param {number} shape.version Versión de formato.
 * @param {number} shape.positions Número de posiciones del recibo.
 * @param {(slot: number) => string | null} shape.textOf Texto del mensaje de una posición, o
 *   `null` si la posición es relleno y se cubre con un resumen señuelo de la biblioteca.
 * @returns {Promise<{ version: number, receipt: string, receiptId: string, requestId: string }>}
 *   Emisión lista para repartir con {@link writeEnvelopes}.
 */
export async function issueReceipt(signer, { version, positions, textOf }) {
  const claims = { v: version, iss: `urn:uuid:${randomUUID()}`, n: positions };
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
  };
  if (kind === "grant") payload.requestId = emission.requestId;
  return new CompactSign(Buffer.from(JSON.stringify(payload)))
    .setProtectedHeader({ alg: "ES256", typ: DELIVERY_TYPE })
    .sign(signer.privateKey);
}

/**
 * Escribe los tres sobres de una emisión: entrega inicial, petición de contexto y ampliación.
 * @param {string} directory Carpeta de destino.
 * @param {ReturnType<typeof createSigner>} signer Emisor de la segunda implementación.
 * @param {object} emission Emisión que se reparte.
 * @param {number} emission.version Versión de formato de las entregas.
 * @param {string} emission.receipt Recibo SD-JWT completo.
 * @param {string} emission.receiptId Identificador del recibo.
 * @param {string} emission.requestId Identificador de la petición de contexto.
 * @param {number} emission.initialSlot Posición revelada en la entrega inicial.
 * @param {number} emission.grantSlot Posición pedida y revelada en la ampliación.
 */
export async function writeEnvelopes(directory, signer, emission) {
  const { version, receiptId, requestId, initialSlot, grantSlot } = emission;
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
