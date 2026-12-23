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
