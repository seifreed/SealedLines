// Adaptador de Node: lectura acotada de los archivos de la línea de órdenes. No depende de
// bibliotecas externas, para poder informar de que faltan.
import { open } from "node:fs/promises";
import { constants } from "node:fs";
import { FILE_INDEXES, VerifyError, checkFileSize } from "./errors.mjs";
import { MAX_FILE } from "./limits.mjs";

/** @import { FileHandle } from "node:fs/promises" */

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
  checkFileSize(stat.size);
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
  checkFileSize(used);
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
 * Lee los archivos en orden; un rechazo queda atribuido a la posición de su archivo.
 * @param {string[]} paths Inicial y, si procede, petición y ampliación.
 * @returns {Promise<Buffer[]>}
 * @throws {VerifyError} `E_READ` o `E_SIZE`, con `file`.
 */
export async function inputs(paths) {
  const bytes = [];
  for (const [i, path] of paths.entries()) {
    try {
      bytes.push(await input(path));
    } catch (error) {
      const file = FILE_INDEXES[i];
      if (error instanceof VerifyError && file !== undefined)
        error.file ??= file;
      throw error;
    }
  }
  return bytes;
}
