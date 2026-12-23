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
import { isRecord } from "../../verify/guards.mjs";
import { sha256 } from "../lib/hash.mjs";
import { outcome, run } from "../lib/process.mjs";

/**
 * Reclamaciones de un recibo tal como las resuelve la biblioteca TS, sin esquema.
 * @typedef {Record<string, unknown>} Claims
 */

/**
 * Entrega firmada: los campos que el ensayo lee de ella, ya comprobados.
 * @typedef {object} SignedDelivery
 * @property {number} v
 * @property {string} receiptId
 * @property {number[]} slots
 * @property {string} presentation
 * @property {string} [requestId]
 */

/**
 * Sobre de una entrega tal como lo escribe Rust: los campos que el ensayo lee, ya comprobados.
 * La entrega inicial lleva la clave pública del emisor; una ampliación, no.
 * @typedef {object} DeliveryEnvelope
 * @property {string} delivery
 * @property {import("jose").JWK} [key]
 */

/**
 * Sobre de una petición de contexto, con los campos que el ensayo lee ya comprobados.
 * @typedef {object} RequestEnvelope
 * @property {string} receiptId
 * @property {string} requestId
 */

/**
 * Lo que el generador Rust v2 declara que debe verse, ya comprobado.
 * @typedef {object} Expectation
 * @property {string} receiptId
 * @property {number} positions
 * @property {number[]} firstVisible
 * @property {number[]} afterGrantVisible
 */

/**
 * Instancia SD-JWT de la biblioteca TS sobre reclamaciones sin esquema.
 * @typedef {SdJwtInstance<Claims>} SdJwt
 */

/**
 * Clave pública del emisor tal como la importa `jose`.
 * @typedef {CryptoKey | Uint8Array} PublicKey
 */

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
export function receiptIdOf(presentation) {
  // `split` siempre devuelve al menos un elemento: sin `~`, el texto entero es el recibo.
  const [receipt = ""] = presentation.split("~");
  return sha256(Buffer.from(receipt, "ascii"), "base64url");
}

/**
 * Objeto anidado bajo una reclamación; falla si no lo es.
 * @param {Record<string, unknown>} claims Reclamaciones que lo contienen.
 * @param {string} name Nombre de la reclamación.
 * @returns {Record<string, unknown>} El objeto de esa reclamación.
 */
export function objectAt(claims, name) {
  const value = claims[name];
  assert.ok(isRecord(value), `La reclamación ${name} debe ser un objeto`);
  return value;
}

/**
 * @param {unknown} value
 * @returns {value is SignedDelivery}
 */
const isSignedDelivery = (value) =>
  isRecord(value) &&
  typeof value.v === "number" &&
  typeof value.receiptId === "string" &&
  typeof value.presentation === "string" &&
  Array.isArray(value.slots) &&
  value.slots.every((slot) => typeof slot === "number") &&
  ["string", "undefined"].includes(typeof value.requestId);

/**
 * @param {unknown} value
 * @returns {value is number[]}
 */
const isNumberList = (value) =>
  Array.isArray(value) && value.every((item) => typeof item === "number");

/**
 * @param {unknown} value
 * @returns {value is DeliveryEnvelope}
 */
const isDeliveryEnvelope = (value) =>
  isRecord(value) &&
  typeof value.delivery === "string" &&
  (value.key === undefined ||
    (isRecord(value.key) && typeof value.key.kty === "string"));

/**
 * @param {unknown} value
 * @returns {value is RequestEnvelope}
 */
const isRequestEnvelope = (value) =>
  isRecord(value) &&
  typeof value.receiptId === "string" &&
  typeof value.requestId === "string";

/**
 * @param {unknown} value
 * @returns {value is Expectation}
 */
const isExpectation = (value) =>
  isRecord(value) &&
  typeof value.receiptId === "string" &&
  typeof value.positions === "number" &&
  isNumberList(value.firstVisible) &&
  isNumberList(value.afterGrantVisible);

/**
 * Lee un documento JSON y comprueba su forma antes de entregarlo con tipo.
 * @template T
 * @param {Buffer} bytes Documento tal como está en el archivo.
 * @param {(value: unknown) => value is T} isShape Guarda de la forma esperada.
 * @param {string} name Qué documento es, para el mensaje si no la cumple.
 * @returns {T} El documento, ya con su forma comprobada.
 */
function parseAs(bytes, isShape, name) {
  /** @type {unknown} */
  const value = JSON.parse(bytes.toString("utf8"));
  assert.ok(isShape(value), `${name} no tiene la forma esperada`);
  return value;
}

/**
 * Sobre de una entrega o de una ampliación.
 * @param {Buffer} bytes Archivo de intercambio.
 * @returns {DeliveryEnvelope} El sobre comprobado.
 */
export const parseDelivery = (bytes) =>
  parseAs(bytes, isDeliveryEnvelope, "El sobre de la entrega");

/**
 * Sobre de una petición de contexto.
 * @param {Buffer} bytes Archivo de intercambio.
 * @returns {RequestEnvelope} El sobre comprobado.
 */
export const parseRequest = (bytes) =>
  parseAs(bytes, isRequestEnvelope, "El sobre de la petición");

/**
 * Lo que el generador Rust v2 declara que debe verse.
 * @param {Buffer} bytes Contenido de `esperado.json`.
 * @returns {Expectation} Lo esperado, comprobado.
 */
export const parseExpectation = (bytes) =>
  parseAs(bytes, isExpectation, "El archivo de lo esperado");

/**
 * Clave pública del emisor de una entrega inicial; falla si el sobre no la lleva.
 * @param {DeliveryEnvelope} envelope Sobre de la entrega inicial.
 * @returns {import("jose").JWK} La clave, como JWK.
 */
export function issuerKey(envelope) {
  assert.ok(envelope.key, "La entrega inicial debe llevar la clave del emisor");
  return envelope.key;
}

/**
 * @param {import("@sd-jwt/core").SdJwtConfig} roles
 * @returns {SdJwt}
 */
const sdJwt = (roles) =>
  new SdJwtInstance({
    hashAlg: "sha-256",
    hasher: async (data, algorithm) =>
      new Uint8Array(
        createHash(algorithm.replace("-", ""))
          .update(typeof data === "string" ? data : new Uint8Array(data))
          .digest(),
      ),
    ...roles,
  });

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
