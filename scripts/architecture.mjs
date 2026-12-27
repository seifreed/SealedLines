// Mide la arquitectura con hechos que no dependen de cómo se llamen las cosas: lo que cada
// crate declara como dependencia y lo que `cargo test` ejecuta (`cargo metadata`), y las huellas
// de los contratos congelados, y las capas de la aplicación de iOS, leídas de sus fuentes Swift
// (decisión 0040). Lo demás lo garantizan el compilador, Clippy y las pruebas del
// control (decisión 0031). Sin argumentos informa y termina con 0; con `--enforce` termina con 1
// si alguna medida incumple. Se ejecuta desde la raíz del repositorio.
import {
  readContracts,
  readPackages,
  readSwiftSources,
  readTestFiles,
} from "./architecture/disk.mjs";
import { measureAll } from "./architecture/index.mjs";
import { failing, render } from "./architecture/report.mjs";
import { rejects } from "./lib/options.mjs";

const OPTIONS = ["--enforce"];

/**
 * Lo que convierte la medida en control: 1 solo si se pide `--enforce` y alguna medida incumple.
 * @param {import("./architecture/types.mjs").Measure[]} measures
 * @param {string[]} args Argumentos de la línea de órdenes.
 * @returns {number} Código de salida.
 */
export const exitCode = (measures, args) =>
  args.includes("--enforce") && failing(measures) > 0 ? 1 : 0;

/**
 * @param {string[]} args Argumentos de la línea de órdenes.
 * @returns {Promise<number>} Código de salida.
 */
export async function main(args) {
  if (rejects(args, OPTIONS, "architecture.mjs [--enforce]")) return 2;
  const root = process.cwd();
  const packages = readPackages(root);
  const { measures, notes } = measureAll({
    packages,
    testFiles: await readTestFiles(root, packages),
    contracts: await readContracts(root),
    swift: await readSwiftSources(root),
  });
  process.stdout.write(render(measures, notes));
  return exitCode(measures, args);
}

if (import.meta.main) process.exitCode = await main(process.argv.slice(2));
