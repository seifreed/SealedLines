import { spawnSync } from "node:child_process";

/**
 * Opciones de `spawnSync` sin la codificación: la salida siempre es texto UTF-8.
 * @typedef {Omit<import("node:child_process").SpawnSyncOptions, "encoding">} RunOptions
 */

/**
 * Lo que `outcome` lee del resultado de `spawnSync`.
 * @typedef {object} Ended
 * @property {number | null} status Estado de salida, si el proceso terminó por sí mismo.
 * @property {string | null} [signal] Señal que lo detuvo.
 * @property {object} [error] Error de arranque, con su `code` si el sistema lo dio.
 */

/**
 * @param {object | undefined} error
 * @returns {string | undefined} Código del sistema (`ENOENT`…), si el error lo lleva.
 */
const systemCode = (error) =>
  error && "code" in error && typeof error.code === "string"
    ? error.code
    : undefined;

/**
 * Motivo de un proceso que no terminó bien: código de arranque, señal o estado de salida.
 * @param {Ended} result Resultado de `spawnSync`.
 * @returns {string} Motivo legible, sin rutas.
 */
export const outcome = (result) =>
  systemCode(result.error) ??
  (result.signal ? `señal ${result.signal}` : `estado ${result.status}`);

/**
 * Primera línea útil de un texto sin rutas: los informes y registros no llevan rutas personales.
 * @param {string | null | undefined} text Texto de diagnóstico, normalmente stderr.
 * @returns {string} Como mucho 200 caracteres; cadena vacía si no hay nada útil.
 */
export const excerpt = (text) =>
  (text ?? "")
    .split("\n")
    .map((line) => line.trim())
    .find(Boolean)
    ?.replace(/(?:[A-Za-z]:)?[\\/][^\s'"]*/g, "<ruta>")
    .slice(0, 200) ?? "";

/**
 * Ejecuta una orden y espera a que termine, con la salida como texto.
 * @param {string} name Ejecutable.
 * @param {string[]} args Argumentos.
 * @param {RunOptions} [options] Opciones de `spawnSync`.
 * @returns {import("node:child_process").SpawnSyncReturns<string>} Resultado sin interpretar.
 */
export const run = (name, args, options = {}) =>
  spawnSync(name, args, { encoding: "utf8", ...options });

/**
 * Ejecuta una orden y devuelve su salida estándar; si no termina bien, lanza un error
 * con el motivo y un extracto de stderr sin rutas.
 * @param {string} name Ejecutable.
 * @param {string[]} args Argumentos.
 * @param {RunOptions} [options] Opciones de `spawnSync`.
 * @returns {string} Salida estándar sin espacios sobrantes.
 */
export function capture(name, args, options = {}) {
  const result = run(name, args, options);
  if (result.status !== 0) {
    const detail = excerpt(result.stderr);
    throw new Error(
      `Falló ${name} ${args[0] ?? ""} (${outcome(result)})${detail ? `: ${detail}` : ""}`,
    );
  }
  return result.stdout.trim();
}

/**
 * Cómo se lanza npm en una plataforma.
 * @typedef {object} NpmCommand
 * @property {string} name Ejecutable, o la orden entera cuando la ejecuta el intérprete.
 * @property {string[]} args Argumentos; vacío cuando van dentro de la orden.
 * @property {boolean} shell Si la ejecuta el intérprete de órdenes.
 */

/** Argumento que puede ir tal cual en una orden del intérprete: sin espacios, comillas ni metacaracteres. */
const PLAIN_ARGUMENT = /^[A-Za-z0-9@._=:/-]+$/;

/**
 * Orden que ejecuta npm. En Windows npm es un `.cmd` y Node solo lo ejecuta a través del
 * intérprete; ahí la orden va entera en una cadena, porque pasar argumentos aparte con el
 * intérprete no los protege y Node lo avisa por stderr (DEP0190). Por eso solo se admiten
 * argumentos que no necesitan protección.
 * @param {string[]} args Argumentos de npm.
 * @param {string} [platform] Plataforma; la de este proceso si no se indica.
 * @returns {NpmCommand}
 * @throws {Error} Si un argumento necesitaría comillas o lleva metacaracteres.
 */
export function npmCommand(args, platform = process.platform) {
  const unsafe = args.find((arg) => !PLAIN_ARGUMENT.test(arg));
  if (unsafe !== undefined)
    throw new Error(
      "Argumento de npm que no puede ir en una orden sin comillas",
    );
  return platform === "win32"
    ? { name: ["npm", ...args].join(" "), args: [], shell: true }
    : { name: "npm", args, shell: false };
}
