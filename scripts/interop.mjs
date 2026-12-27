import { verifyChain } from "../verify/verify.mjs";
import assert from "node:assert/strict";
import { mkdir, mkdtemp, readFile, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { importJWK } from "jose";
import { cargo, ignoredTest } from "./interop/cargo.mjs";
import {
  issuerKey,
  objectAt,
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
import { rejects } from "./lib/options.mjs";

/**
 * @import { Line } from "../verify/types.mjs"
 * @import { SignedDelivery } from "./interop/documents.mjs"
 * @import { Signer } from "./interop/issuer.mjs"
 */

const PRIVATE_MARKER = "PRIVADO_INTEROP_01";
const BUCKET = 16;

/**
 * @param {string} example
 * @param {string} directory
 * @param {string} expectation
 * @param {string} [crate] Crate que contiene el ejemplo.
 */
const generate = (
  example,
  directory,
  expectation,
  crate = "sealedlines-protocol",
) =>
  cargo(
    [
      "run",
      "--locked",
      "--quiet",
      "-p",
      crate,
      "--example",
      example,
      "--",
      directory,
    ],
    expectation,
  );

/**
 * Rust lee lo que emitió la segunda implementación: la prueba `name`, y solo ella, se ejecuta.
 * @param {string} name
 * @param {string} directory
 * @param {string} expectation
 */
const crossCheck = (name, directory, expectation) =>
  ignoredTest("sealedlines-protocol", name, expectation, {
    ...process.env,
    SEALEDLINES_INTEROP_DIR: directory,
  });

/**
 * Texto de una línea; las privadas, y las que no existen, no llevan.
 * @param {Line | undefined} line
 */
const textOf = (line) => (line?.kind === "revealed" ? line.text : undefined);

// Emisión v1 de Rust leída con el verificador propio y con la biblioteca TS.
/** @param {string} directory */
async function checkRustV1(directory) {
  /** @param {string} name */
  const bytesOf = (name) => readFile(join(directory, name));
  const initialBytes = await bytesOf("initial.slines");
  const requestBytes = await bytesOf("request.slines");
  const grantBytes = await bytesOf("grant.slines");
  const initial = parseDelivery(initialBytes);
  const grant = parseDelivery(grantBytes);
  const request = parseRequest(requestBytes);
  const independent = await verifyChain(initialBytes, requestBytes, grantBytes);
  const [firstLine, secondLine] = independent.lines;
  assert.equal(firstLine?.kind, "private");
  assert.equal(textOf(secondLine), "Contexto sintético interop");
  const key = await importJWK(issuerKey(initial), "ES256");
  /** @param {{ delivery: string }} envelope */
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
  /** @type {[SignedDelivery, number, string][]} */
  const deliveries = [
    [first, 3, "Mensaje sintético interop"],
    [second, 2, "Contexto sintético interop"],
  ];
  for (const [delivery, slot, expected] of deliveries) {
    const { payload } = await reader.verify(delivery.presentation);
    const name = slotName(slot);
    assert.equal(objectAt(objectAt(payload, name), name).text, expected);
    assert.equal(Object.keys(objectAt(payload, "m001")).length, 0);
    assert.ok(!JSON.stringify(payload).includes(PRIVATE_MARKER));
  }
}

/**
 * @param {string} directory
 * @param {Signer} signer
 */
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
/** @param {string} directory */
async function checkRustV2(directory) {
  /** @param {string} name */
  const bytesOf = (name) => readFile(join(directory, name));
  const expected = parseExpectation(await bytesOf("esperado.json"));
  const initial = await bytesOf("01-inicial.slines");
  const checked = await verifyChain(
    initial,
    await bytesOf("02-pedir-contexto.slines"),
    await bytesOf("03-ampliacion.slines"),
  );
  /** @param {Line[]} lines */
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
/**
 * @param {Buffer} initial
 * @param {{ firstVisible: number[] }} expected
 */
async function checkLibraryV2(initial, expected) {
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

// Formato 2: recibo rellenado hasta un cubo con resúmenes señuelo.
/**
 * @param {string} directory
 * @param {Signer} signer
 */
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

// Lo que la aplicación de escritorio emite por defecto: el controlador real recorre el
// intercambio sobre SQLCipher y disco, y el verificador independiente y la biblioteca TS leen
// los archivos que dejó escritos. Deben ser del formato 2.
/** @param {string} directory */
async function checkDesktop(directory) {
  const desktop = join(directory, "escritorio");
  await mkdir(desktop);
  generate(
    "interop_desktop",
    desktop,
    "El escritorio debe completar el intercambio del ensayo",
    "sealedlines-desktop",
  );
  const { initial, expected } = await checkRustV2(desktop);
  await checkLibraryV2(initial, expected);
  console.log(
    "Escritorio → Verify e Identity Common TS: la entrega y la ampliación que escribe la aplicación son del formato 2, con cubo de 16 y solo lo autorizado a la vista.",
  );
}

/**
 * Ensayo de ida y vuelta entre el núcleo Rust y la segunda implementación en los formatos 1 y 2,
 * y de lo que emite el escritorio contra el verificador independiente.
 * @param {string[]} args Argumentos de la línea de órdenes; no admite ninguno.
 * @returns {Promise<number>} Código de salida.
 */
export async function main(args) {
  if (rejects(args, [], "interop.mjs")) return 2;
  const directory = await mkdtemp(join(tmpdir(), "sealedlines-interop-"));
  try {
    const signer = createSigner();
    await roundTripV1(directory, signer);
    await roundTripV2(directory, signer);
    await checkDesktop(directory);
  } finally {
    await rm(directory, { recursive: true, force: true });
  }
  return 0;
}

if (import.meta.main) process.exitCode = await main(process.argv.slice(2));
