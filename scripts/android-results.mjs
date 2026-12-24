// Comprueba los informes que dejan las pruebas en dispositivo de Android: termina con 1 si no hay
// ninguna prueba ejecutada, si alguna falló, si se omitió alguna de cámara o si un informe no se
// puede leer. Lo llama `scripts/android.sh --device` después de Gradle.
// Uso: node scripts/android-results.mjs CARPETA
import { readFile } from "node:fs/promises";
import { basename } from "node:path";
import { objections, summarize, testCases } from "./android/results.mjs";
import { byCodeUnit, relativePosix, walkFiles } from "./lib/walk.mjs";

/** @import { TestCase } from "./android/results.mjs" */

const USAGE = "Uso: android-results.mjs CARPETA";
/** Nombre de los informes JUnit que escribe Gradle: uno por dispositivo y conjunto. */
const REPORT = /^TEST-.*\.xml$/;

/**
 * Pruebas de todos los informes de una carpeta; ninguna si la carpeta no existe.
 * @param {string} directory
 * @returns {Promise<TestCase[]>}
 * @throws {Error} Si un informe no se puede leer, nombrándolo.
 */
export async function readResults(directory) {
  /** @type {TestCase[]} */
  const cases = [];
  const files = walkFiles(directory, {
    compare: byCodeUnit,
    tolerateMissing: true,
  });
  for await (const file of files) {
    if (!REPORT.test(basename(file))) continue;
    try {
      cases.push(...testCases(await readFile(file, "utf8")));
    } catch (error) {
      const reason = error instanceof Error ? error.message : String(error);
      throw new Error(
        `No se puede leer el informe ${relativePosix(directory, file)}: ${reason}`,
        { cause: error },
      );
    }
  }
  return cases;
}

/**
 * @param {string[]} args Argumentos de la línea de órdenes.
 * @returns {Promise<number>} Código de salida.
 */
export async function main(args) {
  const [directory, ...rest] = args;
  if (!directory || directory.startsWith("--") || rest.length > 0) {
    console.error(USAGE);
    return 2;
  }
  /** @type {TestCase[]} */
  let cases;
  try {
    cases = await readResults(directory);
  } catch (error) {
    console.error(error instanceof Error ? error.message : String(error));
    return 1;
  }
  const summary = summarize(cases);
  console.log(`Pruebas en dispositivo ejecutadas: ${summary.executed}`);
  if (summary.skipped.length > 0) {
    console.log("Omitidas en este dispositivo:");
    for (const name of summary.skipped) console.log(`  ${name}`);
  }
  const reasons = objections(summary);
  for (const reason of reasons) console.error(reason);
  return reasons.length > 0 ? 1 : 0;
}

if (import.meta.main) process.exitCode = await main(process.argv.slice(2));
