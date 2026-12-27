import { readdir } from "node:fs/promises";
import { join, relative } from "node:path";

/**
 * Orden por unidades de código del nombre, independiente de la configuración regional.
 * @param {{ name: string }} a Primera entrada.
 * @param {{ name: string }} b Segunda entrada.
 * @returns {number} Negativo si `a` va antes, positivo si va después y 0 si los nombres son
 *   iguales, como exige `Array.prototype.sort` a un comparador coherente.
 */
export function byCodeUnit(a, b) {
  if (a.name === b.name) return 0;
  return a.name < b.name ? -1 : 1;
}

/**
 * Orden alfabético del nombre según la configuración regional.
 * @param {{ name: string }} a Primera entrada.
 * @param {{ name: string }} b Segunda entrada.
 * @returns {number} Negativo si `a` va antes, positivo si va después y 0 si son equivalentes.
 */
export const byLocale = (a, b) => a.name.localeCompare(b.name);

/**
 * Ruta de un archivo relativa a un directorio, con `/` en todas las plataformas.
 * @param {string} directory Directorio de referencia.
 * @param {string} file Archivo situado dentro.
 * @returns {string} Ruta relativa con separadores POSIX.
 */
export const relativePosix = (directory, file) =>
  relative(directory, file).split("\\").join("/");

/**
 * Ajustes ya resueltos de un recorrido.
 * @typedef {object} Walk
 * @property {((a: import("node:fs").Dirent, b: import("node:fs").Dirent) => number) | undefined} compare
 * @property {(name: string) => boolean} skip
 * @property {(depth: number) => boolean} descend
 * @property {boolean | undefined} tolerateMissing
 */

/**
 * @param {string} path
 * @param {boolean | undefined} tolerateMissing
 */
async function entriesOf(path, tolerateMissing) {
  try {
    return await readdir(path, { withFileTypes: true });
  } catch (error) {
    // Solo se tolera la carpeta ausente; cualquier otro fallo de lectura debe verse.
    const { code } = /** @type {NodeJS.ErrnoException} */ (error);
    if (tolerateMissing && code === "ENOENT") return [];
    throw error;
  }
}

/**
 * @param {string} path
 * @param {number} depth
 * @param {Walk} options
 * @returns {AsyncGenerator<string>}
 */
async function* visit(path, depth, options) {
  const entries = await entriesOf(path, options.tolerateMissing);
  if (options.compare) entries.sort(options.compare);
  for (const entry of entries) {
    if (options.skip(entry.name)) continue;
    const file = join(path, entry.name);
    if (entry.isFile()) yield file;
    else if (entry.isDirectory() && options.descend(depth))
      yield* visit(file, depth + 1, options);
  }
}

/**
 * Recorre en profundidad los archivos regulares de un directorio.
 * @param {string} directory Directorio de partida.
 * @param {object} [options] Ajustes del recorrido.
 * @param {(a: import("node:fs").Dirent, b: import("node:fs").Dirent) => number} [options.compare]
 *   Orden de las entradas de cada carpeta; sin él se respeta el del sistema de archivos.
 * @param {(name: string) => boolean} [options.skip] Nombres de archivo o carpeta que se omiten.
 * @param {(depth: number) => boolean} [options.descend] Si se entra en las subcarpetas de una
 *   carpeta situada a esa profundidad (0 es el directorio de partida).
 * @param {boolean} [options.tolerateMissing] Trata una carpeta ausente como vacía.
 * @returns {AsyncGenerator<string>} Rutas de los archivos, en orden de recorrido.
 */
export function walkFiles(directory, options = {}) {
  return visit(directory, 0, {
    compare: options.compare,
    skip: options.skip ?? (() => false),
    descend: options.descend ?? (() => true),
    tolerateMissing: options.tolerateMissing,
  });
}
