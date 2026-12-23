import { verifyChain } from "../verify/verify.mjs";
import assert from "node:assert/strict";
import { mkdir, mkdtemp, readFile, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { importJWK } from "jose";
import {
  DELIVERY_TYPE,
  RECEIPT_TYPE,
  cargo,
  createReader,
  createSigner,
  issueReceipt,
  openDelivery,
  receiptIdOf,
  slotName,
  writeEnvelopes,
} from "./interop/factories.mjs";

const PRIVATE_MARKER = "PRIVADO_INTEROP_01";
const BUCKET = 16;

const generate = (example, directory, expectation) =>
  cargo(
    [
      "run",
      "--locked",
      "--quiet",
      "-p",
      "sealedlines-protocol",
      "--example",
      example,
      "--",
      directory,
    ],
    expectation,
  );

const crossCheck = (name, directory, expectation) =>
  cargo(
    ["test", "--locked", "-p", "sealedlines-protocol", name, "--", "--ignored"],
    expectation,
    { ...process.env, SEALEDLINES_INTEROP_DIR: directory },
  );

// Emisión v1 de Rust leída con el verificador propio y con la biblioteca TS.
async function checkRustV1(directory) {
  const read = async (name) =>
    JSON.parse(await readFile(join(directory, name), "utf8"));
  const initial = await read("initial.slines");
  const grant = await read("grant.slines");
  const request = await read("request.slines");
  const independent = await verifyChain(
    Buffer.from(JSON.stringify(initial)),
    Buffer.from(JSON.stringify(request)),
    Buffer.from(JSON.stringify(grant)),
  );
  assert.equal(independent.lines[0].kind, "private");
  assert.equal(independent.lines[1].text, "Contexto sintético interop");
  const key = await importJWK(initial.key, "ES256");
  const outer = async (envelope) => {
    const { type, payload } = await openDelivery(envelope, key);
    assert.equal(type, DELIVERY_TYPE);
    return payload;
  };
  const first = await outer(initial);
  const second = await outer(grant);
  assert.deepEqual(first.slots, [3]);
  assert.deepEqual(second.slots, [2]);
  assert.equal(second.requestId, request.requestId);
  assert.equal(second.receiptId, request.receiptId);
  const receipt = first.presentation.split("~")[0];
  assert.equal(receipt, second.presentation.split("~")[0]);
  assert.equal(receiptIdOf(first.presentation), first.receiptId);
  const reader = createReader(key, RECEIPT_TYPE);
  for (const [delivery, slot, expected] of [
    [first, 3, "Mensaje sintético interop"],
    [second, 2, "Contexto sintético interop"],
  ]) {
    const { payload } = await reader.verify(delivery.presentation);
    assert.equal(payload[slotName(slot)][slotName(slot)].text, expected);
    assert.equal(Object.keys(payload.m001).length, 0);
    assert.ok(!JSON.stringify(payload).includes(PRIVATE_MARKER));
  }
}

async function roundTripV1(directory, signer) {
  generate(
    "interop_generate",
    directory,
    "El generador Rust debe completar el ensayo",
  );
  await checkRustV1(directory);
  const emission = await issueReceipt(signer, {
    version: 1,
    positions: 3,
    textOf: (slot) => `Mensaje ficticio de Node ${slot}`,
  });
  await writeEnvelopes(directory, signer, {
    ...emission,
    initialSlot: 3,
    grantSlot: 2,
  });
  crossCheck(
    "interop_cross_platform",
    directory,
    "Rust debe aceptar la emisión nueva de la segunda implementación",
  );
  console.log(
    "Interoperabilidad de ida y vuelta Rust ↔ Identity Common TS: firmas, recibo estable y selección exacta comprobados.",
  );
}

// Emisión v2 de Rust con el verificador propio: posiciones del recibo y líneas visibles.
async function checkRustV2(directory) {
  const bytesOf = (name) => readFile(join(directory, name));
  const expected = JSON.parse(await bytesOf("esperado.json"));
  const initial = await bytesOf("01-inicial.slines");
  const checked = await verifyChain(
    initial,
    await bytesOf("02-pedir-contexto.slines"),
    await bytesOf("03-ampliacion.slines"),
  );
  const visible = (lines) =>
    lines.filter((l) => l.kind === "revealed").map((l) => l.position);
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

// La biblioteca TS, sin el verificador propio: dieciséis posiciones, una revelada, y ni el
// mensaje real retenido ni el relleno se distinguen (ambos quedan como objeto vacío).
async function checkLibraryV2(initial, expected) {
  const envelope = JSON.parse(initial.toString("utf8"));
  const key = await importJWK(envelope.key, "ES256");
  const { payload: signed } = await openDelivery(envelope, key);
  assert.equal(signed.v, 2);
  const resolved = (await createReader(key).verify(signed.presentation))
    .payload;
  assert.equal(resolved.v, 2);
  assert.equal(resolved.n, BUCKET);
  for (let slot = 1; slot <= BUCKET; slot++)
    assert.equal(
      Object.keys(resolved[slotName(slot)]).length,
      slot === expected.firstVisible[0] ? 1 : 0,
    );
}

// Formato 2: recibo rellenado hasta un cubo con resúmenes señuelo.
async function roundTripV2(directory, signer) {
  const rust = join(directory, "v2");
  await mkdir(rust);
  generate(
    "interop_generate_v2",
    rust,
    "El generador Rust v2 debe completar el ensayo",
  );
  const { initial, expected } = await checkRustV2(rust);
  await checkLibraryV2(initial, expected);
  // Emisión v2 de Node con los señuelos de su biblioteca (`_sd_decoy`): tramo de tres mensajes
  // en las posiciones 9 a 11 de un cubo de 16.
  const emission = await issueReceipt(signer, {
    version: 2,
    positions: BUCKET,
    textOf: (slot) =>
      slot >= 9 && slot <= 11 ? `Mensaje ficticio v2 de Node ${slot}` : null,
  });
  const node = join(directory, "v2-node");
  await mkdir(node);
  await writeEnvelopes(node, signer, {
    ...emission,
    initialSlot: 11,
    grantSlot: 10,
  });
  crossCheck(
    "interop_v2_cross_platform",
    node,
    "Rust debe aceptar la emisión v2 de la segunda implementación",
  );
  console.log(
    "Interoperabilidad v2 de ida y vuelta Rust ↔ Identity Common TS: cubo de 16, señuelos de ambas bibliotecas y posiciones del recibo comprobados.",
  );
}

/**
 * Ensayo de ida y vuelta entre el núcleo Rust y la segunda implementación en los formatos 1 y 2.
 * @returns {Promise<number>} Código de salida.
 */
export async function main() {
  const directory = await mkdtemp(join(tmpdir(), "sealedlines-interop-"));
  try {
    const signer = createSigner();
    await roundTripV1(directory, signer);
    await roundTripV2(directory, signer);
  } finally {
    await rm(directory, { recursive: true, force: true });
  }
  return 0;
}

if (import.meta.main) process.exitCode = await main();
