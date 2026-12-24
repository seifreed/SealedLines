// Revisión de las dependencias de npm de un árbol (`package.json` y lo que `npm outdated` dice
// de él). Separa lo que el repositorio controla, que siempre debe cumplirse, de lo que depende
// de publicaciones ajenas, que es información con fecha. Decisión 0031.
import { isRecord, requireRecord } from "../lib/json.mjs";

/**
 * Lo que `npm outdated --json` dice de un paquete.
 * @typedef {object} Entry
 * @property {string} [current] Versión instalada; falta si el paquete no está instalado.
 * @property {string} [wanted] Última versión que admite el rango declarado.
 * @property {string} latest Última versión publicada.
 */

/**
 * Resultado de consultar el registro: lo atrasado y lo que solo se anota.
 * @typedef {object} Review
 * @property {string[]} failures Paquetes con una versión más nueva que debería estar instalada.
 * @property {string[]} notices Paquetes retenidos a propósito, con su motivo.
 */

/**
 * Árbol de dependencias de npm que se revisa.
 * @typedef {object} Tree
 * @property {string} name Nombre con el que figura en la salida.
 * @property {string} directory Carpeta de su `package.json`, relativa a la raíz.
 * @property {ReadonlyMap<string, string>} held Paquetes retenidos en una versión mayor
 *   anterior, con su motivo.
 */

/**
 * Retenciones del analizador (decisión 0016): se queda en ESLint 9 y TypeScript 6.
 * @type {ReadonlyMap<string, string>}
 */
export const HELD = new Map([
  ["eslint", "eslint-plugin-jsx-a11y 6.10.2 no admite ESLint 10"],
  ["@eslint/js", "acompaña a la versión de ESLint"],
  ["typescript", "typescript-eslint 8.77.0 exige TypeScript <6.1.0"],
]);

/** @type {Tree[]} */
export const TREES = [
  { name: "raíz", directory: ".", held: new Map() },
  { name: "verify", directory: "verify", held: new Map() },
  { name: "lint", directory: "lint", held: HELD },
];

/**
 * Árboles que comparten dependencias y deben declararlas en la misma versión: la página de
 * Verify se empaqueta desde la raíz con el código de `verify/`.
 * @type {[string, string]}
 */
export const SAME_VERSIONS = ["raíz", "verify"];

const EXACT = /^\d+\.\d+\.\d+(-[0-9A-Za-z.-]+)?$/;
const LINE = /^~\d+\.\d+\.\d+$/;
const SECTIONS = ["dependencies", "devDependencies", "optionalDependencies"];

/**
 * @param {unknown} value
 * @returns {value is Entry}
 */
const isEntry = (value) =>
  isRecord(value) &&
  typeof value.latest === "string" &&
  [value.current, value.wanted].every((version) =>
    ["string", "undefined"].includes(typeof version),
  );

/** Clave bajo la que npm devuelve su propio fallo en lugar del listado. */
const FAILURE = "error";

/**
 * Error con el que se rechaza una consulta que npm no llegó a hacer (sin red, registro caído…).
 * Solo cita el código de npm: su resumen puede llevar direcciones y rutas.
 * @param {Record<string, unknown>} failure Lo que npm puso bajo `error`.
 * @returns {Error}
 */
const unreachable = ({ code }) =>
  new Error(
    `npm outdated no pudo consultar el registro (${typeof code === "string" ? code : "sin código"})`,
  );

/**
 * Interpreta la salida de `npm outdated --json`.
 * @param {string} stdout Salida de la orden; vacía si todo está al día.
 * @returns {[name: string, entry: Entry][]} Paquetes con versiones más nuevas, en el orden de npm.
 * @throws {Error} Si npm devolvió su propio fallo o la salida no es el objeto de paquetes que
 *   documenta. Sin registro npm escribe `{"error": {…}}`, que no es un paquete atrasado.
 */
export function parseOutdated(stdout) {
  /** @type {unknown} */
  const listed = JSON.parse(stdout.trim() || "{}");
  if (!isRecord(listed))
    throw new Error("npm outdated no devolvió un objeto de paquetes");
  return Object.entries(listed).map(([name, entry]) => {
    if (isEntry(entry)) return [name, entry];
    if (name === FAILURE && isRecord(entry)) throw unreachable(entry);
    throw new Error(`npm outdated: entrada inesperada para ${name}`);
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

/**
 * Versión que un `package.json` declara para cada dependencia, de cualquier sección.
 * @param {unknown} manifest `package.json` ya leído.
 * @returns {Map<string, string>}
 */
export function declared(manifest) {
  const record = requireRecord(manifest, "package.json");
  /** @type {Map<string, string>} */
  const versions = new Map();
  for (const section of SECTIONS) {
    const entries = record[section];
    if (entries === undefined) continue;
    for (const [name, version] of Object.entries(
      requireRecord(entries, `package.json: ${section}`),
    )) {
      if (typeof version !== "string")
        throw new Error(`package.json: versión de ${name} sin texto`);
      versions.set(name, version);
    }
  }
  return versions;
}

/**
 * Lo que el repositorio controla en un árbol, pase lo que pase en el registro: cada dependencia
 * fija una versión exacta, salvo las retenidas, que fijan su línea (`~x.y.z`) para recibir
 * solo revisiones; y toda retención corresponde a una dependencia que existe.
 * @param {Map<string, string>} versions Dependencias declaradas, de {@link declared}.
 * @param {ReadonlyMap<string, string>} held Paquetes retenidos y su motivo.
 * @returns {string[]} Incumplimientos.
 */
export function pinning(versions, held) {
  /** @type {string[]} */
  const findings = [];
  for (const [name, version] of versions) {
    if (held.has(name)) {
      if (!LINE.test(version))
        findings.push(`${name}: retenido, debe fijar su línea con ~x.y.z`);
    } else if (!EXACT.test(version))
      findings.push(`${name}: ${version} no es una versión exacta`);
  }
  for (const name of held.keys())
    if (!versions.has(name))
      findings.push(`${name}: retenido sin ser una dependencia`);
  return findings;
}

/**
 * Dependencias que dos árboles declaran en versiones distintas.
 * @param {Map<string, string>} one
 * @param {Map<string, string>} other
 * @returns {string[]}
 */
export const mismatched = (one, other) =>
  [...one]
    .filter(([name, version]) => (other.get(name) ?? version) !== version)
    .map(([name, version]) => `${name}: ${version} y ${other.get(name)}`);
