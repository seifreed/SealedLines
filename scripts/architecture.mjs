// Mide los criterios C1–C10 de la decisión 0018 e imprime una tabla. Sin argumentos informa y
// termina con 0; con `--enforce` termina con 1 si alguna medida incumple. Se ejecuta desde la
// raíz del repositorio.
//
// `ARCHITECTURE_TEST_LOG` permite reutilizar la salida de un `cargo test --workspace --locked`
// recién hecho por quien llama, en lugar de repetir las pruebas.
import {
  readContracts,
  readPackages,
  readTests,
  readTree,
  runClippy,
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
  const { measures, notes } = measureAll({
    tree: await readTree(root),
    packages: readPackages(root),
    clippy: runClippy(root),
    tests: await readTests(root, process.env.ARCHITECTURE_TEST_LOG),
    contracts: await readContracts(root),
  });
  process.stdout.write(render(measures, notes));
  return args.includes("--enforce") && failing(measures) > 0 ? 1 : 0;
}

if (import.meta.main) process.exitCode = await main(process.argv.slice(2));
