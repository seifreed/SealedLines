// Control de versiones del analizador. `npm outdated` no sirve tal cual: el
// analizador se queda a propósito en ESLint 9 y TypeScript 6 (decisión 0016).
// Aquí se exige lo demás al día y esas dos líneas en su última revisión.
import { execSync } from "node:child_process";
import { fileURLToPath } from "node:url";

/**
 * Lo que `npm outdated --json` dice de un paquete.
 * @typedef {object} Entry
 * @property {string} [current] Versión instalada; falta si el paquete no está instalado.
 * @property {string} [wanted] Última versión que admite el rango declarado.
 * @property {string} [latest] Última versión publicada.
 */

/**
 * Resultado de la revisión: lo que impide darla por buena y lo que solo se anota.
 * @typedef {object} Review
 * @property {string[]} failures Paquetes con una versión más nueva que debería estar instalada.
 * @property {string[]} notices Paquetes retenidos a propósito, con su motivo.
 */

/**
 * Paquetes retenidos en una versión mayor anterior, con su motivo.
 * @type {ReadonlyMap<string, string>}
 */
export const HELD = new Map([
  ["eslint", "eslint-plugin-jsx-a11y 6.10.2 no admite ESLint 10"],
  ["@eslint/js", "acompaña a la versión de ESLint"],
  ["typescript", "typescript-eslint 8.77.0 exige TypeScript <6.1.0"],
]);

/**
 * @param {unknown} value
 * @returns {value is Record<string, unknown>}
 */
const isRecord = (value) =>
  typeof value === "object" && value !== null && !Array.isArray(value);

/**
 * @param {unknown} value
 * @returns {value is Entry}
 */
const isEntry = (value) =>
  isRecord(value) &&
  [value.current, value.wanted, value.latest].every((version) =>
    ["string", "undefined"].includes(typeof version),
  );

/**
 * Interpreta la salida de `npm outdated --json`.
 * @param {string} stdout Salida de la orden; vacía si todo está al día.
 * @returns {[name: string, entry: Entry][]} Paquetes con versiones más nuevas, en el orden de npm.
 * @throws {Error} Si la salida no es el objeto de paquetes que npm documenta.
 */
export function parseOutdated(stdout) {
  /** @type {unknown} */
  const listed = JSON.parse(stdout.trim() || "{}");
  if (!isRecord(listed))
    throw new Error("npm outdated no devolvió un objeto de paquetes");
  return Object.entries(listed).map(([name, entry]) => {
    if (!isEntry(entry))
      throw new Error(`npm outdated: entrada inesperada para ${name}`);
    return [name, entry];
  });
}

/**
 * Decide qué paquetes están atrasados sin motivo. Uno retenido solo se admite en la última
 * revisión de su línea; cualquier otro debe estar en la última versión publicada.
 * @param {[name: string, entry: Entry][]} listed Paquetes que lista `npm outdated`.
 * @param {ReadonlyMap<string, string>} [held] Paquetes retenidos y su motivo.
 * @returns {Review}
 */
export function review(listed, held = HELD) {
  /** @type {Review} */
  const result = { failures: [], notices: [] };
  for (const [name, { current, wanted, latest }] of listed) {
    const reason = held.get(name);
    if (current !== wanted)
      result.failures.push(`${name}: instalada ${current}, hay ${wanted}`);
    else if (reason === undefined)
      result.failures.push(`${name}: instalada ${current}, hay ${latest}`);
    else
      result.notices.push(
        `${name} ${current} retenido (última ${latest}): ${reason}`,
      );
  }
  return result;
}

/** @returns {string} Salida de `npm outdated --json` en la carpeta del analizador. */
function npmOutdated() {
  const cwd = fileURLToPath(new URL(".", import.meta.url));
  try {
    return execSync("npm outdated --json", { cwd, encoding: "utf8" });
  } catch (error) {
    // `npm outdated` termina con 1 cuando hay algo que listar; sin listado, el fallo es otro.
    const listed =
      error instanceof Error && "stdout" in error ? error.stdout : undefined;
    if (typeof listed === "string" && listed.trim()) return listed;
    throw error;
  }
}

/**
 * Muestra las retenciones y falla si algún paquete del analizador está atrasado sin motivo.
 * @returns {number} Código de salida: 1 si hay paquetes atrasados y 0 en otro caso.
 */
export function main() {
  const { failures, notices } = review(parseOutdated(npmOutdated()));
  for (const notice of notices) console.log(notice);
  if (failures.length === 0) return 0;
  console.error(failures.join("\n"));
  return 1;
}

if (import.meta.main) process.exitCode = main();
