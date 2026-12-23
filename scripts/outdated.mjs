// Revisa las dependencias de npm de los tres árboles del repositorio (raíz, `verify/` y
// `lint/`). Dos clases de control (decisión 0031):
//
// - Lo que el repositorio controla se exige siempre: versiones exactas, retenciones con motivo
//   y las mismas versiones en la raíz y en `verify/`.
// - Lo que depende del registro («hay una versión más nueva») hace fallar la orden por omisión:
//   es la regla del proyecto al cerrar un avance. Con `--report` solo se informa, para que una
//   publicación ajena posterior al commit no ponga en rojo un cambio que no la toca.
//
// Uso: node scripts/outdated.mjs [--report]. Se ejecuta desde la raíz del repositorio.
import { readFile } from "node:fs/promises";
import { join } from "node:path";
import { parseJson } from "./lib/json.mjs";
import { run } from "./lib/process.mjs";
import {
  SAME_VERSIONS,
  TREES,
  declared,
  mismatched,
  parseOutdated,
  pinning,
  review,
} from "./outdated/review.mjs";

/** @import { Review, Tree } from "./outdated/review.mjs" */

const OPTIONS = ["--report"];

/**
 * @param {string} root Raíz del repositorio.
 * @param {Tree} tree
 * @returns {Promise<Map<string, string>>} Dependencias que declara su `package.json`.
 */
async function manifestOf(root, tree) {
  const file = join(root, tree.directory, "package.json");
  return declared(parseJson(await readFile(file, "utf8"), "package.json"));
}

/**
 * Lo que el repositorio controla: no consulta el registro.
 * @param {string} root
 * @param {Tree[]} [trees]
 * @returns {Promise<string[]>} Incumplimientos, con el árbol al que pertenecen.
 */
export async function controlled(root, trees = TREES) {
  /** @type {Map<string, Map<string, string>>} */
  const manifests = new Map();
  /** @type {string[]} */
  const findings = [];
  for (const tree of trees) {
    const versions = await manifestOf(root, tree);
    manifests.set(tree.name, versions);
    findings.push(
      ...pinning(versions, tree.held).map((line) => `${tree.name}: ${line}`),
    );
  }
  const [one, other] = SAME_VERSIONS.map((name) => manifests.get(name));
  if (one && other)
    findings.push(
      ...mismatched(one, other).map(
        (line) => `${SAME_VERSIONS.join(" y ")}: ${line}`,
      ),
    );
  return findings;
}

/**
 * Consulta el registro con `npm outdated`, que termina con 1 cuando hay algo que listar.
 * @param {string} root
 * @param {Tree} tree
 * @returns {Review}
 * @throws {Error} Si npm no llega a dar un listado (sin red, sin instalar…).
 */
export function consult(root, tree) {
  const result = run("npm", ["outdated", "--json"], {
    cwd: join(root, tree.directory),
    shell: process.platform === "win32",
  });
  if (result.status !== 0 && !result.stdout?.trim())
    throw new Error(`npm outdated no dio un listado para ${tree.name}`);
  return review(parseOutdated(result.stdout ?? ""), tree.held);
}

/**
 * Lo que el registro dice de cada árbol. Una consulta que no llega a hacerse cuenta como
 * atraso: no se da por al día lo que no se ha podido comprobar.
 * @param {string} root
 * @returns {Review} Atrasos y retenciones, con el árbol al que pertenecen.
 */
function published(root) {
  /** @type {Review} */
  const all = { failures: [], notices: [] };
  for (const tree of TREES) {
    try {
      const { failures, notices } = consult(root, tree);
      all.failures.push(...failures.map((line) => `${tree.name}: ${line}`));
      all.notices.push(...notices.map((line) => `${tree.name}: ${line}`));
    } catch (error) {
      all.failures.push(error instanceof Error ? error.message : String(error));
    }
  }
  return all;
}

/**
 * Escribe los atrasos: como errores si detienen el control y como avisos si solo informan. En
 * GitHub el aviso queda anotado en la ejecución aunque no la detenga.
 * @param {string[]} behind
 * @param {boolean} report
 */
function announce(behind, report) {
  const prefix =
    report && process.env.GITHUB_ACTIONS === "true" ? "::warning::" : "";
  for (const line of behind)
    (report ? console.log : console.error)(`${prefix}${line}`);
  if (behind.length === 0)
    console.log("Dependencias de npm: ninguna versión más nueva publicada.");
  else if (report)
    console.log(
      `Dependencias de npm: ${behind.length} avisos del registro; no detienen este control.`,
    );
}

/**
 * @param {string[]} args Argumentos de la línea de órdenes.
 * @returns {Promise<number>} Código de salida.
 */
export async function main(args) {
  const unknown = args.filter((arg) => !OPTIONS.includes(arg));
  if (unknown.length > 0) {
    console.error(
      `Opción desconocida: ${unknown.join(" ")}. Uso: outdated.mjs [--report]`,
    );
    return 2;
  }
  const report = args.includes("--report");
  const root = process.cwd();
  const broken = await controlled(root);
  for (const line of broken) console.error(line);
  const { failures, notices } = published(root);
  for (const notice of notices) console.log(notice);
  announce(failures, report);
  return broken.length > 0 || (failures.length > 0 && !report) ? 1 : 0;
}

if (import.meta.main) process.exitCode = await main(process.argv.slice(2));
