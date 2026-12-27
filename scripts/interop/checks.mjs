// Lo que el ensayo comprueba de una emisión de Rust ya escrita en una carpeta: con el verificador
// independiente y, por separado, con la biblioteca TS (Identity Common).
import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { join } from "node:path";
import { importJWK } from "jose";
import { verifyChain } from "../../verify/verify.mjs";
import {
  issuerKey,
  objectAt,
  parseDelivery,
  parseExpectation,
  parseRequest,
} from "./documents.mjs";
import {
  DELIVERY_TYPE,
  RECEIPT_TYPE,
  receiptIdOf,
  slotName,
} from "./format.mjs";
import { createReader, openDelivery } from "./reader.mjs";

/**
 * @import { Line } from "../../verify/types.mjs"
 * @import { SignedDelivery } from "./documents.mjs"
 */

/** Texto del mensaje que los generadores de Rust nunca revelan. */
export const PRIVATE_MARKER = "PRIVADO_INTEROP_01";
/** Posiciones de un recibo del formato 2. */
export const BUCKET = 16;

/**
 * Los tres archivos de un intercambio, tal como están en disco.
 * @typedef {object} Exchange
 * @property {Buffer} initial Entrega inicial.
 * @property {Buffer} request Petición de contexto.
 * @property {Buffer} grant Ampliación.
 */

/**
 * @param {string} directory
 * @param {[initial: string, request: string, grant: string]} names
 * @returns {Promise<Exchange>}
 */
async function readExchange(directory, [initial, request, grant]) {
  /** @param {string} name */
  const bytesOf = (name) => readFile(join(directory, name));
  return {
    initial: await bytesOf(initial),
    request: await bytesOf(request),
    grant: await bytesOf(grant),
  };
}

/**
 * Texto de una línea; `null` en las que la cadena no revela.
 * @param {Line} line
 */
const textOf = (line) => (line.kind === "revealed" ? line.text : null);

/**
 * Posiciones reveladas.
 * @param {Line[]} lines
 */
const visible = (lines) =>
  lines.filter((line) => line.kind === "revealed").map((line) => line.position);

/**
 * El verificador independiente lee la emisión v1 de Rust: la primera línea sigue privada y las
 * otras dos llevan el contexto pedido y el mensaje de la entrega inicial.
 * @param {Exchange} exchange Archivos del intercambio.
 */
export async function checkVerifierV1({ initial, request, grant }) {
  const { lines } = await verifyChain(initial, request, grant);
  assert.deepEqual(lines.map(textOf), [
    null,
    "Contexto sintético interop",
    "Mensaje sintético interop",
  ]);
}

/**
 * Las dos firmas exteriores de un intercambio v1, leídas con `jose`: la entrega inicial revela
 * la posición 3 y la ampliación la 2, sobre el mismo recibo y en respuesta a la petición.
 * @param {Exchange} exchange Archivos del intercambio.
 * @param {import("./reader.mjs").PublicKey} key Clave pública del emisor.
 * @returns {Promise<[first: SignedDelivery, second: SignedDelivery]>}
 */
async function openExchangeV1({ initial, request, grant }, key) {
  /** @param {Buffer} bytes */
  const outer = async (bytes) => {
    const { type, payload } = await openDelivery(parseDelivery(bytes), key);
    assert.equal(type, DELIVERY_TYPE);
    return payload;
  };
  const asked = parseRequest(request);
  const first = await outer(initial);
  const second = await outer(grant);
  assert.deepEqual(first.slots, [3]);
  assert.deepEqual(second.slots, [2]);
  assert.equal(second.requestId, asked.requestId);
  assert.equal(second.receiptId, asked.receiptId);
  assert.equal(
    first.presentation.split("~")[0],
    second.presentation.split("~")[0],
  );
  assert.equal(receiptIdOf(first.presentation), first.receiptId);
  return [first, second];
}

/**
 * La biblioteca TS lee la emisión v1 de Rust sin el verificador propio: firmas exteriores, recibo
 * estable y, en cada presentación, solo la posición que su entrega declara.
 * @param {Exchange} exchange Archivos del intercambio.
 */
export async function checkLibraryV1(exchange) {
  const key = await importJWK(
    issuerKey(parseDelivery(exchange.initial)),
    "ES256",
  );
  const [first, second] = await openExchangeV1(exchange, key);
  const reader = createReader(key, RECEIPT_TYPE);
  /** @type {[SignedDelivery, number, string][]} */
  const deliveries = [
    [first, 3, "Mensaje sintético interop"],
    [second, 2, "Contexto sintético interop"],
  ];
  for (const [delivery, slot, expected] of deliveries) {
    const { payload } = await reader.verify(delivery.presentation);
    const name = slotName(slot);
    assert.equal(objectAt(objectAt(payload, name), name).text, expected);
    assert.deepEqual(objectAt(payload, "m001"), {});
    assert.ok(!JSON.stringify(payload).includes(PRIVATE_MARKER));
  }
}

/**
 * Emisión v1 de Rust leída con el verificador propio y con la biblioteca TS.
 * @param {string} directory Carpeta donde el generador dejó los tres archivos.
 */
export async function checkRustV1(directory) {
  const exchange = await readExchange(directory, [
    "initial.slines",
    "request.slines",
    "grant.slines",
  ]);
  await checkVerifierV1(exchange);
  await checkLibraryV1(exchange);
}

/**
 * Emisión v2 de Rust con el verificador propio: posiciones del recibo y líneas visibles, las
 * que el generador declara en `esperado.json`.
 * @param {string} directory Carpeta donde el generador dejó los archivos.
 * @returns {Promise<{ initial: Buffer, expected: import("./documents.mjs").Expectation }>}
 *   Entrega inicial y lo esperado, para {@link checkLibraryV2}.
 */
export async function checkRustV2(directory) {
  const expected = parseExpectation(
    await readFile(join(directory, "esperado.json")),
  );
  const { initial, request, grant } = await readExchange(directory, [
    "01-inicial.slines",
    "02-pedir-contexto.slines",
    "03-ampliacion.slines",
  ]);
  const checked = await verifyChain(initial, request, grant);
  assert.equal(checked.format, 2);
  assert.equal(checked.receipt_id, expected.receiptId);
  assert.equal(checked.lines.length, expected.positions);
  assert.deepEqual(visible(checked.lines), expected.afterGrantVisible);
  assert.deepEqual(
    visible((await verifyChain(initial)).lines),
    expected.firstVisible,
  );
  assert.ok(!JSON.stringify(checked).includes(PRIVATE_MARKER));
  return { initial, expected };
}

/**
 * La biblioteca TS, sin el verificador propio, ante una entrega inicial v2: dieciséis posiciones,
 * una revelada, y ni el mensaje real retenido ni el relleno se distinguen (ambos quedan como
 * objeto vacío).
 * @param {Buffer} initial Entrega inicial.
 * @param {{ firstVisible: number[] }} expected Lo que el generador declara que debe verse.
 */
export async function checkLibraryV2(initial, expected) {
  const envelope = parseDelivery(initial);
  const key = await importJWK(issuerKey(envelope), "ES256");
  const { payload: signed } = await openDelivery(envelope, key);
  assert.equal(signed.v, 2);
  const resolved = (await createReader(key).verify(signed.presentation))
    .payload;
  assert.equal(resolved.v, 2);
  assert.equal(resolved.n, BUCKET);
  for (let slot = 1; slot <= BUCKET; slot++)
    assert.equal(
      Object.keys(objectAt(resolved, slotName(slot))).length,
      slot === expected.firstVisible[0] ? 1 : 0,
    );
}
