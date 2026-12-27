// Ayudas de las pruebas del ensayo de interoperabilidad; ningún script las importa. Escriben lo
// que dejaría un generador de Rust, con claves efímeras y mensajes ficticios, y dejan alterar
// cada pieza antes de firmarla para probar que el ensayo la comprueba.
import { randomUUID } from "node:crypto";
import { writeFile } from "node:fs/promises";
import { join } from "node:path";
import { CompactSign } from "jose";
import {
  DELIVERY_TYPE,
  RECEIPT_TYPE,
  receiptIdOf,
  slotName,
} from "./interop/format.mjs";
import { createSigner } from "./interop/issuer.mjs";

/** @import { Signer } from "./interop/issuer.mjs" */

/**
 * Forma de una emisión: el recibo y las dos posiciones que se revelan.
 * @typedef {object} Shape
 * @property {number} version Versión de formato.
 * @property {number} positions Posiciones del recibo.
 * @property {(slot: number) => string | null} textOf Texto de una posición; `null` es relleno.
 * @property {number} initialSlot Posición de la entrega inicial.
 * @property {number} grantSlot Posición de la ampliación.
 * @property {string} [receiptType] Tipo de cabecera del recibo, si no es el del formato.
 * @property {Record<string, unknown>} [claims] Reclamaciones de más en el recibo.
 */

/**
 * Lo que se va a firmar, aún alterable.
 * @typedef {object} Draft
 * @property {Signer} signer Emisor efímero.
 * @property {string} receipt Recibo completo.
 * @property {string} deliveryType Tipo de cabecera de las dos entregas.
 * @property {Record<string, unknown>} initial Contenido firmado de la entrega inicial.
 * @property {Record<string, unknown>} request Petición de contexto.
 * @property {Record<string, unknown>} grant Contenido firmado de la ampliación.
 * @property {Record<string, unknown>} expected Contenido de `esperado.json`.
 */

/**
 * Archivos de un intercambio, tal como quedarían en disco.
 * @typedef {object} Files
 * @property {Buffer} initial
 * @property {Buffer} request
 * @property {Buffer} grant
 * @property {Buffer} expected
 */

/** El marcador que los generadores de Rust ponen en el mensaje que nunca revelan. */
const MARKER = "PRIVADO_INTEROP_01";

/**
 * Lo que emite `interop_generate`: tres mensajes, se revela el tercero y se pide el segundo.
 * @type {Shape}
 */
export const RUST_V1 = {
  version: 1,
  positions: 3,
  textOf: (slot) =>
    [MARKER, "Contexto sintético interop", "Mensaje sintético interop"][
      slot - 1
    ] ?? null,
  initialSlot: 3,
  grantSlot: 2,
};

/**
 * Lo que emite `interop_generate_v2`: tres mensajes en las posiciones 5 a 7 de un cubo de 16.
 * @type {Shape}
 */
export const RUST_V2 = {
  version: 2,
  positions: 16,
  textOf: (slot) =>
    [MARKER, "Contexto ficticio v2", "Mensaje ficticio v2"][slot - 5] ?? null,
  initialSlot: 7,
  grantSlot: 6,
};

/**
 * Emite un recibo con la forma dada.
 * @param {Signer} signer
 * @param {Shape} shape
 * @returns {Promise<string>} Recibo SD-JWT completo.
 */
export async function issue(signer, shape) {
  /** @type {Record<string, unknown>} */
  const claims = {
    v: shape.version,
    iss: `urn:uuid:${randomUUID()}`,
    n: shape.positions,
    ...shape.claims,
  };
  /** @type {Record<string, object>} */
  const frame = {};
  for (let slot = 1; slot <= shape.positions; slot++) {
    const name = slotName(slot);
    const text = shape.textOf(slot);
    claims[name] = text === null ? {} : { [name]: { alias: "A", text } };
    frame[name] = text === null ? { _sd_decoy: 1 } : { _sd: [name] };
  }
  return signer.issuer.issue(claims, frame, {
    header: { typ: shape.receiptType ?? RECEIPT_TYPE },
  });
}

/**
 * Presentación de un recibo que revela las posiciones indicadas.
 * @param {Signer} signer
 * @param {string} receipt
 * @param {number[]} slots
 * @returns {Promise<string>}
 */
export const present = (signer, receipt, slots) =>
  signer.issuer.present(
    receipt,
    Object.fromEntries(
      slots.map((slot) => [slotName(slot), { [slotName(slot)]: true }]),
    ),
  );

/**
 * @param {Signer} signer
 * @param {Record<string, unknown>} payload
 * @param {string} typ
 */
const seal = (signer, payload, typ) =>
  new CompactSign(Buffer.from(JSON.stringify(payload)))
    .setProtectedHeader({ alg: "ES256", typ })
    .sign(signer.privateKey);

/**
 * Lo que emitiría Rust con esa forma, sin firmar todavía.
 * @param {Shape} shape
 * @returns {Promise<Draft>}
 */
async function draft(shape) {
  const signer = createSigner();
  const receipt = await issue(signer, shape);
  const receiptId = receiptIdOf(receipt);
  const requestId = randomUUID();
  const { version: v, initialSlot, grantSlot } = shape;
  return {
    signer,
    receipt,
    deliveryType: DELIVERY_TYPE,
    initial: {
      v,
      kind: "initial",
      receiptId,
      slots: [initialSlot],
      presentation: await present(signer, receipt, [initialSlot]),
    },
    request: { v: 1, kind: "request", receiptId, requestId, slot: grantSlot },
    grant: {
      v,
      kind: "grant",
      receiptId,
      slots: [grantSlot],
      presentation: await present(signer, receipt, [grantSlot]),
      requestId,
    },
    expected: {
      format: v,
      receiptId,
      positions: shape.positions,
      firstVisible: [initialSlot],
      afterGrantVisible: [grantSlot, initialSlot].sort((a, b) => a - b),
    },
  };
}

/**
 * Los archivos de un intercambio con la forma dada. `alter` recibe lo que se va a firmar y puede
 * cambiarlo: así se obtiene una emisión bien firmada que incumple una sola cosa.
 * @param {Shape} shape
 * @param {(draft: Draft) => void | Promise<void>} [alter]
 * @returns {Promise<Files>}
 */
export async function emit(shape, alter = () => {}) {
  const drafted = await draft(shape);
  await alter(drafted);
  const { signer, deliveryType, initial, request, grant, expected } = drafted;
  /** @param {unknown} value */
  const bytes = (value) => Buffer.from(JSON.stringify(value));
  return {
    initial: bytes({
      v: shape.version,
      kind: "initial",
      key: signer.jwk,
      delivery: await seal(signer, initial, deliveryType),
    }),
    request: bytes(request),
    grant: bytes({
      v: shape.version,
      kind: "grant",
      delivery: await seal(signer, grant, deliveryType),
    }),
    expected: bytes(expected),
  };
}

/** Nombres de los archivos que deja cada generador de Rust. */
export const NAMES = {
  v1: {
    initial: "initial.slines",
    request: "request.slines",
    grant: "grant.slines",
  },
  v2: {
    initial: "01-inicial.slines",
    request: "02-pedir-contexto.slines",
    grant: "03-ampliacion.slines",
    expected: "esperado.json",
  },
};

/**
 * Escribe un intercambio en una carpeta con los nombres de un generador.
 * @param {string} directory
 * @param {Partial<Record<keyof Files, string>>} names
 * @param {Files} files
 */
export async function save(directory, names, files) {
  for (const key of /** @type {(keyof Files)[]} */ (Object.keys(files))) {
    const name = names[key];
    if (name !== undefined) await writeFile(join(directory, name), files[key]);
  }
}
