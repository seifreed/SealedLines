import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { mkdtemp, readFile, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { importJWK } from "jose";
import { verifyChain } from "../verify/verify.mjs";
import { at } from "./testing.mjs";
import {
  issuerKey,
  parseDelivery,
  parseExpectation,
  parseRequest,
} from "./interop/documents.mjs";
import {
  DELIVERY_TYPE,
  RECEIPT_TYPE,
  receiptIdOf,
  slotName,
} from "./interop/format.mjs";
import {
  createSigner,
  issueReceipt,
  writeEnvelopes,
} from "./interop/issuer.mjs";
import { createReader, openDelivery } from "./interop/reader.mjs";
import { sdJwt } from "./interop/sdjwt.mjs";

/** @import { Line } from "../verify/types.mjs" */

// Emite con claves efímeras, escribe los tres sobres en un temporal y los devuelve leídos.
/**
 * @param {Parameters<typeof issueReceipt>[1]} shape
 * @param {{ initialSlot: number, grantSlot: number }} slots
 */
async function emit(shape, slots) {
  const directory = await mkdtemp(join(tmpdir(), "sealedlines-interop-test-"));
  try {
    const signer = createSigner();
    const emission = await issueReceipt(signer, shape);
    await writeEnvelopes(directory, signer, { ...emission, ...slots });
    /** @param {string} name */
    const read = (name) => readFile(join(directory, `${name}.slines`));
    return {
      emission,
      initial: await read("initial"),
      request: await read("request"),
      grant: await read("grant"),
    };
  } finally {
    await rm(directory, { recursive: true });
  }
}
/** @param {Line[]} lines */
const visible = (lines) =>
  lines.filter((line) => line.kind === "revealed").map((line) => line.position);

test("las posiciones se nombran con tres dígitos", () => {
  assert.equal(slotName(1), "m001");
  assert.equal(slotName(16), "m016");
});

test("el hasher SD-JWT conserva los bytes de una Uint8Array", async () => {
  const bytes = new Uint8Array([0, 1, 127, 128, 255]);
  const instance = /** @type {unknown} */ (sdJwt({}));
  const { hasher } =
    /** @type {{ userConfig: { hasher: import("@sd-jwt/core").Hasher } }} */ (
      instance
    ).userConfig;
  const actual = await hasher(
    /** @type {ArrayBuffer} */ (/** @type {unknown} */ (bytes)),
    "sha-256",
  );
  const expected = createHash("sha256").update(bytes).digest();
  assert.deepEqual(Buffer.from(actual), expected);
});

test("el identificador del recibo solo depende del JWT emisor", () => {
  assert.equal(receiptIdOf("abc~uno~"), receiptIdOf("abc~dos~tres~"));
  assert.equal(
    receiptIdOf("abc"),
    "ungWv48Bz-pBQUDeXa4iI7ADYaOWF3qctBD_YfIAFa0",
  );
});

test("una emisión v1 de Node supera al verificador independiente", async () => {
  const { emission, initial, request, grant } = await emit(
    { version: 1, positions: 3, textOf: (slot) => `Ficticio ${slot}` },
    { initialSlot: 3, grantSlot: 2 },
  );
  const first = await verifyChain(initial);
  assert.equal(first.receipt_id, emission.receiptId);
  assert.deepEqual(visible(first.lines), [3]);
  const chain = await verifyChain(initial, request, grant);
  assert.deepEqual(visible(chain.lines), [2, 3]);
  assert.equal(at(chain.lines, 1, "text"), "Ficticio 2");
  assert.deepEqual(JSON.parse(request.toString("utf8")), {
    v: 1,
    kind: "request",
    receiptId: emission.receiptId,
    requestId: emission.requestId,
    slot: 2,
  });
});

test("una emisión v2 de Node rellena el cubo con señuelos", async () => {
  const { initial, request, grant } = await emit(
    {
      version: 2,
      positions: 16,
      textOf: (slot) => (slot >= 9 && slot <= 11 ? `Ficticio ${slot}` : null),
    },
    { initialSlot: 11, grantSlot: 10 },
  );
  const chain = await verifyChain(initial, request, grant);
  assert.equal(chain.format, 2);
  assert.equal(chain.lines.length, 16);
  assert.deepEqual(visible(chain.lines), [10, 11]);
});

test("la entrega va firmada y el lector exige el tipo de recibo indicado", async () => {
  const { emission, initial, grant } = await emit(
    { version: 1, positions: 3, textOf: (slot) => `Ficticio ${slot}` },
    { initialSlot: 1, grantSlot: 2 },
  );
  const envelope = parseDelivery(initial);
  const key = await importJWK(issuerKey(envelope), "ES256");
  const { type, payload } = await openDelivery(envelope, key);
  assert.equal(type, DELIVERY_TYPE);
  assert.deepEqual(Object.keys(payload), [
    "v",
    "kind",
    "receiptId",
    "slots",
    "presentation",
  ]);
  assert.deepEqual(payload.slots, [1]);
  const granted = await openDelivery(parseDelivery(grant), key);
  assert.equal(granted.payload.requestId, emission.requestId);
  for (const reader of [createReader(key), createReader(key, RECEIPT_TYPE)]) {
    const resolved = (await reader.verify(payload.presentation)).payload;
    assert.equal(at(resolved, "m001", "m001", "text"), "Ficticio 1");
    assert.deepEqual(resolved.m002, {});
  }
  await assert.rejects(
    createReader(key, "otro+tipo").verify(payload.presentation),
  );
  const stranger = await importJWK(createSigner().jwk, "ES256");
  await assert.rejects(openDelivery(envelope, stranger));
  await assert.rejects(createReader(stranger).verify(payload.presentation));
});

test("un documento de Rust sin su forma se rechaza antes de usarlo", () => {
  /** @param {unknown} value */
  const bytes = (value) => Buffer.from(JSON.stringify(value));
  const key = { kty: "EC" };
  assert.deepEqual(parseDelivery(bytes({ delivery: "a.b.c", key })), {
    delivery: "a.b.c",
    key,
  });
  assert.deepEqual(
    issuerKey(parseDelivery(bytes({ delivery: "x", key }))),
    key,
  );
  assert.throws(() => issuerKey(parseDelivery(bytes({ delivery: "x" }))));
  for (const broken of [
    null,
    [],
    {},
    { delivery: 1 },
    { delivery: "x", key: "k" },
    { delivery: "x", key: {} },
  ])
    assert.throws(() => parseDelivery(bytes(broken)), /forma esperada/);
  const request = { receiptId: "r", requestId: "p" };
  assert.deepEqual(parseRequest(bytes(request)), request);
  for (const broken of [
    null,
    {},
    { receiptId: "r" },
    { receiptId: "r", requestId: 2 },
  ])
    assert.throws(() => parseRequest(bytes(broken)), /forma esperada/);
  const expected = {
    receiptId: "r",
    positions: 16,
    firstVisible: [11],
    afterGrantVisible: [10, 11],
  };
  assert.deepEqual(parseExpectation(bytes(expected)), expected);
  for (const broken of [
    null,
    { ...expected, positions: "16" },
    { ...expected, firstVisible: ["11"] },
    { ...expected, afterGrantVisible: undefined },
  ])
    assert.throws(() => parseExpectation(bytes(broken)), /forma esperada/);
  assert.throws(() => parseDelivery(Buffer.from("{")), SyntaxError);
});
