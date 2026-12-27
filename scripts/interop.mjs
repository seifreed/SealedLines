import { mkdir, mkdtemp, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { cargo, ignoredTest } from "./interop/cargo.mjs";
import {
  BUCKET,
  checkLibraryV2,
  checkRustV1,
  checkRustV2,
} from "./interop/checks.mjs";
import {
  createSigner,
  issueReceipt,
  writeEnvelopes,
} from "./interop/issuer.mjs";
import { rejects } from "./lib/options.mjs";

/**
 * @import { Signer } from "./interop/issuer.mjs"
 */

/**
 * Forma del recibo v1 que emite la segunda implementación: tres mensajes ficticios.
 * @type {Parameters<typeof issueReceipt>[1]}
 */
export const NODE_V1 = {
  version: 1,
  positions: 3,
  textOf: (slot) => `Mensaje ficticio de Node ${slot}`,
};

/**
 * Forma del recibo v2 que emite la segunda implementación, con los señuelos de su biblioteca
 * (`_sd_decoy`): tramo de tres mensajes en las posiciones 9 a 11 de un cubo de 16.
 * @type {Parameters<typeof issueReceipt>[1]}
 */
export const NODE_V2 = {
  version: 2,
  positions: BUCKET,
  textOf: (slot) =>
    slot >= 9 && slot <= 11 ? `Mensaje ficticio v2 de Node ${slot}` : null,
};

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
  const emission = await issueReceipt(signer, NODE_V1);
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
  const emission = await issueReceipt(signer, NODE_V2);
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
