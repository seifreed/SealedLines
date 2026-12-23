// Mide la arquitectura con hechos que no dependen de cómo se llamen las cosas: lo que cada
// crate declara como dependencia y lo que `cargo test` ejecuta (`cargo metadata`), y las huellas
// de los contratos congelados. Lo demás lo garantizan el compilador, Clippy y las pruebas del
// control (decisión 0031). Sin argumentos informa y termina con 0; con `--enforce` termina con 1
// si alguna medida incumple. Se ejecuta desde la raíz del repositorio.
import {
  readContracts,
  readPackages,
  readTestFiles,
} from "./architecture/disk.mjs";
import { measureAll } from "./architecture/index.mjs";
import { failing, render } from "./architecture/report.mjs";

const OPTIONS = ["--enforce"];

/**
 * @param {string[]} args Argumentos de la línea de órdenes.
 * @returns {Promise<number>} Código de salida.
 */
export async function main(args) {
  const unknown = args.filter((arg) => !OPTIONS.includes(arg));
  if (unknown.length > 0) {
    console.error(
      `Opción desconocida: ${unknown.join(" ")}. Uso: architecture.mjs [--enforce]`,
    );
    return 2;
  }
  const root = process.cwd();
  const packages = readPackages(root);
  const { measures, notes } = measureAll({
    packages,
    testFiles: await readTestFiles(root, packages),
    contracts: await readContracts(root),
  });
  process.stdout.write(render(measures, notes));
  return args.includes("--enforce") && failing(measures) > 0 ? 1 : 0;
}

if (import.meta.main) process.exitCode = await main(process.argv.slice(2));
