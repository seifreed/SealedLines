import assert from "node:assert/strict";
import { mkdtemp, readFile, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { importJWK } from "jose";
import { verifyChain } from "../verify/verify.mjs";
import { at } from "./testing.mjs";
import { issuerKey, parseDelivery } from "./interop/documents.mjs";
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
import { sha256 } from "./lib/hash.mjs";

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
  assert.equal(slotName(1234), "m1234");
});

test("el identificador del recibo solo depende del JWT emisor", () => {
  assert.equal(receiptIdOf("abc~uno~"), receiptIdOf("abc~dos~tres~"));
  const abc = "ungWv48Bz-pBQUDeXa4iI7ADYaOWF3qctBD_YfIAFa0";
  assert.equal(receiptIdOf("abc"), abc);
  assert.equal(receiptIdOf("abc~uno~\ndos~"), abc);
  // El JWT es ASCII: un carácter de fuera cuenta como un solo octeto, no como su UTF-8.
  assert.equal(receiptIdOf("ñ"), sha256(Buffer.from([0xf1]), "base64url"));
  assert.notEqual(receiptIdOf("ñ"), sha256("ñ", "base64url"));
});

test("una emisión v1 de Node supera al verificador independiente", async () => {
  /** @type {number[]} */
  const asked = [];
  const { emission, initial, request, grant } = await emit(
    {
      version: 1,
      positions: 3,
      textOf: (slot) => {
        // Cada posición del recibo, una vez y en orden: ni la 0 ni una de más.
        assert.ok(asked.push(slot) <= 3, `Posición de más: ${slot}`);
        return `Ficticio ${slot}`;
      },
    },
    { initialSlot: 3, grantSlot: 2 },
  );
  assert.deepEqual(asked, [1, 2, 3]);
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
  // La revelación lleva su sal: 32 octetos al azar, en base64url.
  const disclosure = at(payload.presentation.split("~"), 1);
  assert.equal(typeof disclosure, "string");
  const [salt, name] = JSON.parse(
    Buffer.from(String(disclosure), "base64url").toString(),
  );
  assert.equal(name, "m001");
  assert.equal(Buffer.from(salt, "base64url").length, 32);
  assert.match(salt, /^[A-Za-z0-9_-]{43}$/);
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
