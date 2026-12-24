// Revisa las dependencias de npm de los tres árboles del repositorio (raíz, `verify/` y
// `lint/`). Dos clases de control (decisión 0031):
//
// - Lo que el repositorio controla se exige siempre: versiones exactas, retenciones con motivo
//   y las mismas versiones en la raíz y en `verify/`.
// - Lo que depende del registro («hay una versión más nueva») hace fallar la orden por omisión:
//   es la regla del proyecto al cerrar un avance. Con `--report` solo se informa, para que una
//   publicación ajena posterior al commit no ponga en rojo un cambio que no la toca.
// - Una consulta que no llega a hacerse (sin red, registro caído) no es un paquete atrasado ni
//   permite decir «al día»: detiene la orden y, con `--report`, queda como aviso.
//
// Uso: node scripts/outdated.mjs [--report]. Se ejecuta desde la raíz del repositorio.
import { readFile } from "node:fs/promises";
import { join } from "node:path";
import { parseJson } from "./lib/json.mjs";
import { rejects } from "./lib/options.mjs";
import { npmCommand, run } from "./lib/process.mjs";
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
  const npm = npmCommand(["outdated", "--json"]);
  const result = run(npm.name, npm.args, {
    cwd: join(root, tree.directory),
    shell: npm.shell,
  });
  if (result.status !== 0 && !result.stdout?.trim())
    throw new Error("npm outdated no dio un listado");
  return review(parseOutdated(result.stdout ?? ""), tree.held);
}

/**
 * Lo que el registro dice de todos los árboles.
 * @typedef {object} Published
 * @property {string[]} failures Atrasos, con su árbol.
 * @property {string[]} notices Retenciones, con su árbol.
 * @property {string[]} unchecked Consultas que no llegaron a hacerse, con su árbol.
 */

/**
 * Lo que el registro dice de cada árbol. Una consulta que no llega a hacerse se anota aparte:
 * no es un atraso ni permite dar nada por al día.
 * @param {string} root
 * @returns {Published} Atrasos, retenciones y consultas fallidas, con el árbol al que pertenecen.
 */
function published(root) {
  /** @type {Published} */
  const all = { failures: [], notices: [], unchecked: [] };
  for (const tree of TREES) {
    try {
      const { failures, notices } = consult(root, tree);
      all.failures.push(...failures.map((line) => `${tree.name}: ${line}`));
      all.notices.push(...notices.map((line) => `${tree.name}: ${line}`));
    } catch (error) {
      const reason = error instanceof Error ? error.message : String(error);
      all.unchecked.push(`${tree.name}: ${reason}`);
    }
  }
  return all;
}

/**
 * Escribe lo que el registro ha dicho, o que no ha dicho nada: como errores si detiene el control
 * y como avisos si solo informa. En GitHub el aviso queda anotado en la ejecución aunque no la
 * detenga. Con alguna consulta sin hacer no se resume «al día»: no se ha comprobado.
 * @param {Published} published
 * @param {boolean} report
 */
function announce({ failures, unchecked }, report) {
  const prefix =
    report && process.env.GITHUB_ACTIONS === "true" ? "::warning::" : "";
  const write = report ? console.log : console.error;
  for (const line of [...failures, ...unchecked]) write(`${prefix}${line}`);
  if (unchecked.length > 0)
    write(
      `${prefix}Dependencias de npm: ${unchecked.length} consultas al registro no se pudieron hacer; no se da nada por al día.`,
    );
  else if (failures.length === 0)
    console.log("Dependencias de npm: ninguna versión más nueva publicada.");
  else if (report)
    console.log(
      `Dependencias de npm: ${failures.length} avisos del registro; no detienen este control.`,
    );
}

/**
 * @param {string[]} args Argumentos de la línea de órdenes.
 * @returns {Promise<number>} Código de salida.
 */
export async function main(args) {
  if (rejects(args, OPTIONS, "outdated.mjs [--report]")) return 2;
  const report = args.includes("--report");
  const root = process.cwd();
  const broken = await controlled(root);
  for (const line of broken) console.error(line);
  const registry = published(root);
  for (const notice of registry.notices) console.log(notice);
  announce(registry, report);
  const pending = registry.failures.length + registry.unchecked.length;
  return broken.length > 0 || (pending > 0 && !report) ? 1 : 0;
}

if (import.meta.main) process.exitCode = await main(process.argv.slice(2));
