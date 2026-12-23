// Lectura acotada de los archivos de la línea de órdenes. No depende de bibliotecas externas.
import { open } from "node:fs/promises";
import { constants } from "node:fs";
import { VerifyError } from "./errors.mjs";
import { MAX_FILE } from "./limits.mjs";

/**
 * @import { FileHandle } from "node:fs/promises"
 * @import { FileIndex } from "./errors.mjs"
 */

/** Fallo al leer uno de los archivos de la línea de órdenes; el error original queda en `cause`. */
export class InputError extends Error {
  /**
   * @param {FileIndex} file Posición del archivo en la línea de órdenes.
   * @param {unknown} cause
   */
  constructor(file, cause) {
    super("Lectura fallida", { cause });
    this.name = "InputError";
    this.file = file;
  }
}

/**
 * Abre solo para leer, sin seguir enlaces simbólicos ni bloquearse en un dispositivo.
 * @param {string} path
 * @returns {Promise<FileHandle>}
 */
async function openForReading(path) {
  const flags =
    constants.O_RDONLY |
    (constants.O_NOFOLLOW ?? 0) |
    (constants.O_NONBLOCK ?? 0);
  try {
    return await open(path, flags);
  } catch (error) {
    throw new VerifyError("E_READ", { cause: error });
  }
}

/**
 * Lee un archivo regular hasta el límite; un byte de más demuestra que lo supera.
 * @param {FileHandle} file
 * @returns {Promise<Buffer>}
 */
async function readBounded(file) {
  const stat = await file.stat();
  if (!stat.isFile()) throw new VerifyError("E_READ");
  if (stat.size > MAX_FILE) throw new VerifyError("E_SIZE");
  const buffer = Buffer.alloc(MAX_FILE + 1);
  let used = 0;
  while (used < buffer.length) {
    const { bytesRead } = await file.read(
      buffer,
      used,
      buffer.length - used,
      used,
    );
    if (!bytesRead) break;
    used += bytesRead;
  }
  if (used > MAX_FILE) throw new VerifyError("E_SIZE");
  return buffer.subarray(0, used);
}

/**
 * Contenido de un archivo de la línea de órdenes.
 * @param {string} path
 * @returns {Promise<Buffer>}
 * @throws {VerifyError} `E_READ` o `E_SIZE`.
 */
async function input(path) {
  const file = await openForReading(path);
  try {
    return await readBounded(file);
  } catch (error) {
    if (error instanceof VerifyError) throw error;
    throw new VerifyError("E_READ", { cause: error });
  } finally {
    await file.close();
  }
}

/**
 * Lee los archivos en orden; un fallo queda atribuido a la posición de su archivo.
 * @param {string[]} paths
 * @returns {Promise<Buffer[]>}
 */
export async function inputs(paths) {
  const bytes = [];
  for (const [i, path] of paths.entries()) {
    try {
      bytes.push(await input(path));
    } catch (error) {
      throw new InputError(/** @type {FileIndex} */ (i + 1), error);
    }
  }
  return bytes;
}
