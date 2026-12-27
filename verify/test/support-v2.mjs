// Emisiones del formato 2: recibo rellenado hasta un cubo con resúmenes señuelo.
import { readFile } from "node:fs/promises";
import { randomUUID } from "node:crypto";
import {
  bytes,
  ephemeralIssuer,
  EXAMPLES_DIR,
  receiptIdOf,
} from "./support.mjs";

/** @import { ChainResult } from "../types.mjs" */

/**
 * Forma de una emisión v2.
 * @typedef {object} Shape
 * @property {number} size Mensajes reales, contiguos.
 * @property {number} start Posición del primer mensaje real.
 * @property {number} bucket Posiciones del recibo.
 * @property {number} receiptV Versión que declara el recibo.
 */

/** @param {string} name Ejemplo fijo del formato 2, con extensión. */
export const fixedV2 = async (name) =>
  readFile(new URL(`interop-v2/${name}`, EXAMPLES_DIR));
/** @param {number} slot */
export const position = (slot) => `m${String(slot).padStart(3, "0")}`;
/** @param {ChainResult} result */
export const revealedPositions = (result) =>
  result.lines.filter((l) => l.kind === "revealed").map((l) => l.position);
// Declaraciones y marco del recibo: mensajes reales en el tramo y señuelos en el resto.
/** @param {Shape} shape */
function bucketClaims({ size, start, bucket, receiptV }) {
  /** @type {Record<string, unknown>} */
  const claims = { v: receiptV, iss: `urn:uuid:${randomUUID()}`, n: bucket };
  /** @type {Record<string, object>} */
  const frame = {};
  const last = start + size - 1;
  for (let slot = 1; slot <= bucket; slot++) {
    const name = position(slot);
    if (slot >= start && slot <= last) {
      claims[name] = {
        [name]: {
          alias: "A",
          text: slot === last ? "Mensaje v2" : `PRIVADO_V2_${slot}`,
        },
      };
      frame[name] = { _sd: [name] };
    } else {
      claims[name] = {};
      frame[name] = { _sd_decoy: 1 };
    }
  }
  return { claims, frame };
}

// Petición y ampliación del mensaje anterior al revelado.
/** @param {Awaited<ReturnType<typeof freshV2>>} made */
async function expansion({ make, signJws, receiptId, requestId, last }) {
  const slot = last - 1;
  const second = await make("grant", slot);
  return {
    second,
    request: bytes({ v: 1, kind: "request", receiptId, requestId, slot }),
    grant: bytes({ v: 2, kind: "grant", delivery: await signJws(second) }),
  };
}

const DEFAULT_SHAPE = { size: 3, start: 6, bucket: 16, receiptV: 2 };

/**
 * Emisión v2 de Node: `size` mensajes reales contiguos a partir de `start`; el resto del cubo son
 * señuelos de la biblioteca. Revela el último mensaje.
 * @param {Partial<Shape>} [shape]
 */
export async function freshV2(shape = {}) {
  const { size, start, bucket, receiptV } = { ...DEFAULT_SHAPE, ...shape };
  const { signJws, signEncoded, issuer, key } = ephemeralIssuer();
  const { claims, frame } = bucketClaims({ size, start, bucket, receiptV });
  const full = await issuer.issue(claims, frame, {
    header: { typ: "sealedlines+sd-jwt" },
  });
  const receiptId = receiptIdOf(full);
  const requestId = randomUUID();
  /**
   * @param {"initial" | "grant"} kind
   * @param {number} slot
   */
  const make = async (kind, slot) => ({
    v: 2,
    kind,
    receiptId,
    slots: [slot],
    presentation: await issuer.present(full, {
      [position(slot)]: { [position(slot)]: true },
    }),
    ...(kind === "grant" ? { requestId } : {}),
  });
  const last = start + size - 1;
  const first = await make("initial", last);
  return {
    key,
    signJws,
    signEncoded,
    make,
    first,
    last,
    receiptId,
    requestId,
    initial: bytes({
      v: 2,
      kind: "initial",
      key,
      delivery: await signJws(first),
    }),
  };
}

/**
 * Emisión v2 de Node con la petición y la ampliación del mensaje anterior al revelado; el tramo
 * necesita al menos dos mensajes.
 * @param {Partial<Shape>} [shape]
 */
export async function freshChainV2(shape = {}) {
  const made = await freshV2(shape);
  return { ...made, ...(await expansion(made)) };
}
