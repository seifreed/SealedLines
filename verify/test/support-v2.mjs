// Emisiones del formato 2: recibo rellenado hasta un cubo con resúmenes señuelo.
import { readFile } from "node:fs/promises";
import { randomUUID } from "node:crypto";
import {
  bytes,
  ephemeralIssuer,
  EXAMPLES_DIR,
  receiptIdOf,
} from "./support.mjs";

export const fixedV2 = async (name) =>
  readFile(new URL(`interop-v2/${name}`, EXAMPLES_DIR));
export const position = (slot) => `m${String(slot).padStart(3, "0")}`;
export const revealedPositions = (result) =>
  result.lines.filter((l) => l.kind === "revealed").map((l) => l.position);
// Declaraciones y marco del recibo: mensajes reales en el tramo y señuelos en el resto.
function bucketClaims({ size, start, bucket, receiptV }) {
  const claims = { v: receiptV, iss: `urn:uuid:${randomUUID()}`, n: bucket };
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
async function expansion({ make, signJws, receiptId, requestId, slot }) {
  const second = await make("grant", slot);
  return {
    second,
    request: bytes({ v: 1, kind: "request", receiptId, requestId, slot }),
    grant: bytes({ v: 2, kind: "grant", delivery: await signJws(second) }),
  };
}

const DEFAULT_SHAPE = { size: 3, start: 6, bucket: 16, receiptV: 2 };

// Emisión v2 de Node: `size` mensajes reales contiguos a partir de `start`; el resto del cubo son
// señuelos de la biblioteca. Revela el último mensaje y amplía con el anterior, si existe.
export async function freshV2(shape = {}) {
  const { size, start, bucket, receiptV } = { ...DEFAULT_SHAPE, ...shape };
  const { signJws, issuer, key } = ephemeralIssuer();
  const { claims, frame } = bucketClaims({ size, start, bucket, receiptV });
  const full = await issuer.issue(claims, frame, {
    header: { typ: "sealedlines+sd-jwt" },
  });
  const receiptId = receiptIdOf(full);
  const requestId = randomUUID();
  const make = async (kind, slot, v = 2) => ({
    v,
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
  const result = {
    key,
    signJws,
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
  if (size === 1) return result;
  const slot = last - 1;
  return {
    ...result,
    ...(await expansion({ make, signJws, receiptId, requestId, slot })),
  };
}
